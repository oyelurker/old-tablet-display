use super::{Config, Session, Statistics, Status};
use crate::{Result, adb, capture, display, encoder, frame, touch, transport};
use std::{
    net::{TcpListener, TcpStream},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::Win32::{Media::MediaFoundation::*, System::Com::*};

pub(crate) struct Media<'a>(&'a Session);
impl<'a> Media<'a> {
    pub(crate) fn start(session: &'a Session) -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(format!("Windows Media Foundation unavailable: {error}").into());
            }
        }
        Ok(Self(session))
    }
}
impl Drop for Media<'_> {
    fn drop(&mut self) {
        unsafe {
            if let Err(e) = MFShutdown() {
                self.0.failure(format!("MFShutdown failed: {e}"));
            }
            CoUninitialize();
        }
    }
}

struct Workers<'a> {
    session: &'a Session,
    handles: Vec<JoinHandle<()>>,
}
impl Workers<'_> {
    fn spawn(&mut self, name: &str, run: impl FnOnce(Session) + Send + 'static) -> Result<()> {
        let session = self.session.clone();
        self.handles
            .push(thread::Builder::new().name(name.into()).spawn(move || {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(session.clone())))
                    .is_err()
                {
                    session.failure("background worker panicked".into());
                }
            })?);
        Ok(())
    }
}
impl Drop for Workers<'_> {
    fn drop(&mut self) {
        self.session.cancel();
        for h in self.handles.drain(..) {
            if h.join().is_err() {
                self.session.failure("worker join failed".into());
            }
        }
    }
}

pub(super) fn run(
    session: &Session,
    mut options: Config,
    ports: [u16; 2],
    target: touch::Target,
) -> Result<()> {
    if session.stopped() {
        return Ok(());
    }
    let bind = |port| {
        TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("Cannot bind port {port}: {e}"))
    };
    let listener = bind(ports[0])?;
    let control = bind(ports[1])?;
    listener.set_nonblocking(true)?;
    control.set_nonblocking(true)?;
    display::set_thread_dpi_awareness()?;
    if session.stopped() {
        return Ok(());
    }
    let extended = (options.display_mode == super::DisplayMode::Extend)
        .then(|| display::Extended::start(session, &mut options))
        .transpose()?;
    if session.stopped() {
        return Ok(());
    }
    capture::discover(options.monitor, options.display_number, session)
        .map_err(|e| format!("Cannot select a display: {e}"))?;
    let _media = Media::start(session)?;
    let mut workers = Workers {
        session,
        handles: Vec::new(),
    };
    let mut authority = crate::pairing::Authority::new(session)?;
    let tls = authority.config();
    let input = target.clone();
    let (ready, startup) = std::sync::mpsc::sync_channel(1);
    workers.spawn("touch listener", move |s| {
        let dpi = display::set_thread_dpi_awareness();
        let failed = dpi.is_err();
        if ready.send(dpi).is_ok() && !failed {
            touch::listen(control, input, &s, tls);
        }
    })?;
    startup.recv()??;
    if session.stopped() {
        return Ok(());
    }
    if options.skip_adb {
        session.usb(Status::WaitingForViewer)
    } else {
        session.usb(Status::WaitingForUsb);
        let client = options.adb.clone();
        let serial = options.serial.clone();
        workers.spawn("adb watcher", move |s| adb::watch(s, client, serial))?;
    }
    session.log(format!(
        "Listening on 127.0.0.1:{} (video), 127.0.0.1:{} (touch)",
        ports[0], ports[1]
    ));
    while let Some(socket) = accept(&listener, session)? {
        let Ok((socket, lease)) = authority.video(socket, session) else {
            if !session.stopped() && !session.0.state.lock().unwrap().view.viewer_rejected {
                session.update(|s| s.view.viewer_rejected = true);
                session.log("Viewer rejected. Update both apps and compare pairing codes. Restart Display to change tablets.");
            }
            continue;
        };
        session.update(|s| s.view.viewer_rejected = false);
        if let Some(display) = &extended {
            options.display_number = Some(display.output()?);
        }
        let tablet_size = extended.as_ref().and_then(|display| display.tablet_size);
        if let Err(e) = stream(session, socket, lease, &options, &target, tablet_size) {
            session.log(format!("Session ended: {e}"));
        }
        session.disconnected();
    }
    Ok(())
}

pub(crate) fn accept(
    listener: &TcpListener,
    session: &Session,
) -> std::io::Result<Option<TcpStream>> {
    while !session.stopped() {
        match listener.accept() {
            Ok((socket, _)) => {
                socket.set_nonblocking(false)?;
                return Ok(Some(socket));
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                session.wait(Duration::from_millis(40));
            }
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

fn publish(session: &Session, window: &mut Instant, frames: &mut u64, bytes: &mut u64, total: u64) {
    let elapsed = window.elapsed().as_secs_f64();
    let stats = Statistics {
        fps: *frames as f64 / elapsed,
        bps: (*bytes as f64 * 8.0 / elapsed) as u64,
        frames: total,
    };
    session.update(|s| s.view.stats = stats);
    *frames = 0;
    *bytes = 0;
    *window = Instant::now();
}
fn stream(
    session: &Session,
    socket: crate::pairing::Secure,
    lease: crate::pairing::Lease,
    options: &Config,
    target: &touch::Target,
    tablet_size: Option<(u32, u32)>,
) -> Result<()> {
    socket
        .sock
        .set_read_timeout(Some(Duration::from_millis(1)))?;
    let probe = socket.sock.try_clone()?;
    let mut tx = transport::Sender::new(socket)?;
    let mut source = capture::Capture::open(capture::discover(
        options.monitor,
        options.display_number,
        session,
    )?)?;
    let (width, height) = stream_size(options, source.surface.dimensions(), tablet_size);
    let mut frame = frame::Frame::new(&source.surface, width, height)?;
    session.update(|s| s.view.output_size = Some((frame.width, frame.height)));
    let rate = options.rate;
    session.log(format!(
        "Encoding {}x{} at {} Mbps, up to {} fps",
        frame.width,
        frame.height,
        rate.bps / 1_000_000,
        rate.fps
    ));
    let interval = Duration::from_secs_f64(1.0 / rate.fps as f64);
    let mut encoder = encoder::Encoder::new(&frame, options.software, rate, session);
    let mut pixels = Vec::new();
    let mut config = Vec::new();
    let mut retry = false;
    let _active = target.activate(source.bounds, lease);
    let mut window = Instant::now();
    let (mut frames, mut bytes, mut total) = (0u64, 0u64, 0u64);
    while !session.stopped() {
        let start = Instant::now();
        // An encoder may skip a picture for rate control. Prefer a newer capture,
        // otherwise retry the converted frame so the final pointer move arrives.
        if source.grab(&mut pixels, if retry { 0 } else { 100 })? {
            frame.convert(&pixels);
        } else if !retry {
            match probe.peek(&mut [0]) {
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    if window.elapsed() >= Duration::from_secs(1) && total > 0 {
                        publish(session, &mut window, &mut frames, &mut bytes, total);
                    }
                    continue;
                }
                _ => return Ok(()),
            }
        }
        encoder.encode(&frame)?;
        let stream = &encoder.stream;
        retry = stream.frame.is_empty();
        if config != stream.config {
            tx.send(1, &stream.config)?;
            bytes += stream.config.len() as u64 + 4;
            config.clone_from(&stream.config);
        }
        if !retry {
            tx.send(2, &stream.frame)?;
            bytes += stream.frame.len() as u64 + 4;
            frames += 1;
            total += 1;
            if total == 1 {
                session.update(|s| {
                    if !s.cancelled {
                        s.view.status = Status::Streaming;
                        s.view.stats.frames = 1;
                    }
                });
            }
            if window.elapsed() >= Duration::from_secs(1) {
                publish(session, &mut window, &mut frames, &mut bytes, total);
            }
        }
        session.wait(interval.saturating_sub(start.elapsed()));
    }
    Ok(())
}

fn stream_size(
    options: &Config,
    (w, h): (usize, usize),
    tablet_size: Option<(u32, u32)>,
) -> (Option<usize>, Option<usize>) {
    if options.width.is_some() || options.height.is_some() {
        return (options.width, options.height);
    }
    let limit = options.max_long_edge.unwrap_or(w.max(h)).min(w.max(h));
    // Some virtual drivers expose only 16:9 modes. Map the whole desktop to
    // the panel in that case; touch already uses normalized surface coordinates.
    if let Some((tw, th)) = tablet_size {
        return capped_size(tw as usize, th as usize, limit);
    }
    capped_size(w, h, limit)
}

fn capped_size(w: usize, h: usize, limit: usize) -> (Option<usize>, Option<usize>) {
    let edge = w.max(h);
    let scale = |n: usize| ((n * limit.min(edge) / edge) & !1).max(2);
    (Some(scale(w)), Some(scale(h)))
}

#[test]
fn extend_fills_the_panel_with_a_widescreen_driver() {
    let mut options = Config::default();
    let source = (1920, 1080);
    let tablet = Some((1920, 1200));
    assert_eq!(
        stream_size(&options, source, tablet),
        (Some(1920), Some(1200))
    );
    options.max_long_edge = Some(1440);
    assert_eq!(
        stream_size(&options, source, tablet),
        (Some(1440), Some(900))
    );
    assert_eq!(stream_size(&options, source, None), (Some(1440), Some(810)));
    options.max_long_edge = None;
    options.width = Some(1280);
    assert_eq!(stream_size(&options, source, tablet), (Some(1280), None));
}

#[test]
fn presets_scale_without_upscaling() {
    for (w, h, cap, x, y) in [
        (1920, 1200, 1440, 1440, 900),
        (1920, 1200, 1280, 1280, 800),
        (1080, 1920, 1440, 810, 1440),
        (1281, 721, 1440, 1280, 720),
    ] {
        assert_eq!(capped_size(w, h, cap), (Some(x), Some(y)));
    }
}
