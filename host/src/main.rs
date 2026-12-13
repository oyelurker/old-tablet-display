mod adb;
mod capture;
mod display;
mod encoder;
mod frame;
mod h264;
mod touch;
mod transport;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn video_options() -> Result<()> {
        let parse = |args: &str| Options::parse(args.split_whitespace().map(String::from));
        let defaults = parse("")?;
        assert!(!defaults.auto_display && !defaults.skip_adb);
        let manual = parse("--auto-display --skip-adb")?;
        assert!(manual.auto_display && manual.skip_adb);
        assert_eq!((defaults.width, defaults.height), (None, None));
        assert_eq!((defaults.rate.bps, defaults.rate.fps), (10_000_000, 30));
        let custom = parse("--width 1440 --height 900 --bitrate 8 --fps 60")?;
        assert_eq!((custom.width, custom.height), (Some(1440), Some(900)));
        assert_eq!((custom.rate.bps, custom.rate.fps), (8_000_000, 60));
        for invalid in ["--fps 0", "--width -1", "--height", "--bitrate 99999"] {
            assert!(parse(invalid).is_err());
        }
        Ok(())
    }

    #[test]
    fn software_loopback() -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let mut client = TcpStream::connect(listener.local_addr()?)?;
        client.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut sender = transport::Sender::new(listener.accept()?.0)?;
        let surface = frame::Surface {
            width: 320,
            height: 240,
            rotation: 1,
        };
        let image = frame::Frame::new(&surface, None, None)?;
        let mut encoder =
            encoder::Encoder::new(&image, true, Options::parse(std::iter::empty())?.rate);
        encoder.encode(&image)?;
        let stream = encoder.stream;
        assert_eq!(&stream.config[..9], &[1, 64, 0, 240, 0, 0, 0, 1, 103]);
        assert!(
            stream
                .frame
                .windows(5)
                .any(|s| s[..4] == [0, 0, 0, 1] && s[4] & 31 == 5)
        );
        for (kind, data) in [(1, stream.config), (2, stream.frame), (2, vec![42; 65537])] {
            let reader = std::thread::spawn(move || {
                let mut header = [0; 4];
                client.read_exact(&mut header).unwrap();
                assert_eq!(header[0], kind);
                header[0] = 0;
                let mut received = vec![0; u32::from_be_bytes(header) as usize];
                client.read_exact(&mut received).unwrap();
                (client, received)
            });
            sender.send(kind, &data)?;
            let (next, received) = reader.join().unwrap();
            assert_eq!(received, data);
            client = next;
        }
        Ok(())
    }
}

use std::{
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};
use windows::Win32::{Media::MediaFoundation::*, System::Com::*};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Options {
    monitor: Option<u32>,
    skip_adb: bool,
    auto_display: bool,
    software: bool,
    width: Option<usize>,
    height: Option<usize>,
    rate: encoder::Rate,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self> {
        let mut options = Self {
            monitor: None,
            skip_adb: false,
            auto_display: false,
            software: false,
            width: None,
            height: None,
            rate: encoder::Rate {
                bps: 10_000_000,
                fps: 30,
            },
        };
        while let Some(arg) = args.next() {
            let mut number = |max: u32| -> Result<u32> {
                args.next()
                    .and_then(|s| s.parse().ok())
                    .filter(|v| (1..=max).contains(v))
                    .ok_or_else(|| format!("{arg} requires an integer from 1 to {max}").into())
            };
            match arg.as_str() {
                "--skip-adb" => options.skip_adb = true,
                "--auto-display" => options.auto_display = true,
                "--software" => options.software = true,
                "--monitor" => options.monitor = Some(number(u32::MAX)?),
                "--width" => options.width = Some(number(16384)? as usize),
                "--height" => options.height = Some(number(16384)? as usize),
                "--bitrate" => options.rate.bps = number(i32::MAX as u32 / 1_000_000)? * 1_000_000,
                "--fps" => options.rate.fps = number(240)?,
                _ => return Err("Usage: old-tablet-display [--monitor N] [--skip-adb] [--auto-display] [--software] [--width px] [--height px] [--bitrate mbps] [--fps n]".into()),
            }
        }
        Ok(options)
    }
}

fn session(socket: TcpStream, options: &Options, target: &touch::Target) -> Result<()> {
    socket.set_read_timeout(Some(Duration::from_millis(1)))?;
    let probe = socket.try_clone()?;
    let mut tx = transport::Sender::new(socket)?;
    let mut source = capture::Capture::open(capture::discover(options.monitor)?)?;
    let mut frame = frame::Frame::new(&source.surface, options.width, options.height)?;
    let rate = options.rate;
    eprintln!(
        "Encoding {}x{} at {} Mbps, up to {} fps",
        frame.width,
        frame.height,
        rate.bps / 1_000_000,
        rate.fps
    );
    let interval = Duration::from_secs_f64(1.0 / rate.fps as f64);
    let mut encoder = encoder::Encoder::new(&frame, options.software, rate);
    let mut pixels = Vec::new();
    let mut config = Vec::new();
    let mut retry = false;
    let _active = target.activate(source.bounds);
    while !display::stopping() {
        let start = Instant::now();
        // OpenH264 may skip a picture for rate control. Prefer a newer capture,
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
            config.clone_from(&stream.config);
        }
        if !retry {
            tx.send(2, &stream.frame)?;
        }
        std::thread::sleep(interval.saturating_sub(start.elapsed()));
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut options = Options::parse(std::env::args().skip(1))?;
    let listener = TcpListener::bind("127.0.0.1:7000")?;
    let control = TcpListener::bind("127.0.0.1:7001")?;
    display::set_thread_dpi_awareness()
        .map_err(|e| format!("Cannot set capture DPI awareness: {e}"))?;
    let _display = options
        .auto_display
        .then(display::Extended::start)
        .transpose()?;
    capture::discover(options.monitor).map_err(|e| format!("Cannot select a display: {e}"))?;
    if !options.skip_adb {
        adb::watch()?;
    }
    let target = touch::listen(control)?;
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|e| format!("Cannot initialize COM: {e}"))?;
        if MFStartup(MF_VERSION, MFSTARTUP_FULL).is_err() {
            options.software = true;
        }
    }
    eprintln!("Listening on 127.0.0.1:7000 (video), 127.0.0.1:7001 (touch)");
    listener.set_nonblocking(options.auto_display)?;
    while !display::stopping() {
        let socket = match listener.accept() {
            Ok((socket, _)) => socket,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        socket.set_nonblocking(false)?;
        if let Err(e) = session(socket, &options, &target) {
            eprintln!("Session ended: {e}");
        }
    }
    Ok(())
}
