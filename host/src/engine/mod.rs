#[cfg(test)]
pub(crate) use worker::Media;
pub(crate) use worker::accept;
#[cfg(test)]
mod tests;
mod worker;
use crate::{Monitor, Rate, Result};
use std::{
    sync::{
        Arc, Condvar, Mutex,
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayMode {
    #[default]
    Mirror,
    Extend,
}

#[derive(Clone, Debug)]
pub struct Config {
    /// Legacy CLI index (with DISPLAY number fallback).
    pub monitor: Option<u32>,
    /// Exact Windows DISPLAY number. Never fall back to a different screen.
    pub display_number: Option<u32>,
    /// Preset cap evaluated after Windows has applied the display topology.
    pub max_long_edge: Option<usize>,
    pub skip_adb: bool,
    pub adb: crate::Adb,
    pub serial: Option<String>,
    pub touch_enabled: bool,
    pub display_mode: DisplayMode,
    pub software: bool,
    pub width: Option<usize>,
    pub height: Option<usize>,
    pub rate: Rate,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            monitor: None,
            display_number: None,
            max_long_edge: None,
            skip_adb: false,
            adb: Default::default(),
            serial: None,
            touch_enabled: true,
            display_mode: DisplayMode::Mirror,
            software: false,
            width: None,
            height: None,
            rate: Rate {
                bps: 10_000_000,
                fps: 30,
            },
        }
    }
}
impl Config {
    pub fn validate(&self) -> Result<()> {
        if self.display_mode == DisplayMode::Extend
            && (self.monitor.is_some() || self.display_number.is_some())
        {
            return Err("Extend selects the virtual output automatically".into());
        }
        if self.monitor.is_some() && self.display_number.is_some() {
            return Err("choose one display selector".into());
        }
        if let Some(limit) = self.max_long_edge
            && (!(2..=16384).contains(&limit) || self.width.is_some() || self.height.is_some())
        {
            return Err("invalid preset dimensions".into());
        }
        if self.monitor == Some(0) || self.display_number == Some(0) {
            return Err("monitor numbers start at 1".into());
        }
        if [self.width, self.height]
            .into_iter()
            .flatten()
            .any(|n| !(1..=16384).contains(&n))
        {
            return Err("invalid output dimensions".into());
        }
        if !(1..=240).contains(&self.rate.fps) || !(1..=i32::MAX as u32).contains(&self.rate.bps) {
            return Err("invalid video rate".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    CheckingPrerequisites,
    SetupRequired,
    WaitingForUsb,
    Authorizing,
    WaitingForViewer,
    Streaming,
    Reconnecting,
    Stopping,
    RecoverableError,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Statistics {
    pub fps: f64,
    pub bps: u64,
    pub frames: u64,
}
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub usb_serial: Option<String>,
    pub session: u64,
    pub status: Status,
    pub display: Option<Monitor>,
    pub touch_connected: bool,
    pub encoder: Option<&'static str>,
    pub stats: Statistics,
    pub output_size: Option<(usize, usize)>,
    pub error: Option<String>,
    pub viewer_rejected: bool,
}
#[derive(Clone, Debug)]
pub struct Event {
    pub session: u64,
    pub kind: EventKind,
}
#[derive(Clone, Debug)]
pub enum EventKind {
    Changed(Snapshot),
    Log(String),
}

type Subscribers = Arc<Mutex<Vec<SyncSender<Event>>>>;
#[derive(Default)]
struct State {
    view: Snapshot,
    cancelled: bool,
    usb: Status,
}
#[derive(Default)]
struct Shared {
    gate: crate::pairing::Gate,
    state: Mutex<State>,
    wake: Condvar,
    subscribers: Subscribers,
}
#[derive(Default, Clone)]
pub(crate) struct Session(Arc<Shared>);
impl Session {
    pub(crate) fn gate(&self) -> &crate::pairing::Gate {
        &self.0.gate
    }
    fn emit(&self, id: u64, kind: EventKind) {
        let event = Event { session: id, kind };
        self.0.subscribers.lock().unwrap().retain(|tx| {
            !matches!(
                tx.try_send(event.clone()),
                Err(TrySendError::Disconnected(_))
            )
        });
    }
    pub fn log(&self, message: impl Into<String>) {
        let id = self.0.state.lock().unwrap().view.session;
        self.emit(id, EventKind::Log(message.into()))
    }
    fn update(&self, f: impl FnOnce(&mut State)) {
        let mut s = self.0.state.lock().unwrap();
        f(&mut s);
        self.emit(s.view.session, EventKind::Changed(s.view.clone()));
    }
    pub fn stopped(&self) -> bool {
        self.0.state.lock().unwrap().cancelled
    }
    pub fn wait(&self, d: Duration) -> bool {
        let s = self.0.state.lock().unwrap();
        self.0
            .wake
            .wait_timeout_while(s, d, |s| !s.cancelled)
            .unwrap()
            .0
            .cancelled
    }
    fn cancel(&self) {
        self.update(|s| {
            if !matches!(s.view.status, Status::Idle | Status::RecoverableError) {
                s.view.status = Status::Stopping;
            }
            s.cancelled = true;
        });
        self.0.wake.notify_all();
    }
    pub fn failure(&self, message: String) {
        self.update(|s| {
            s.cancelled = true;
            match &mut s.view.error {
                Some(e) => {
                    e.push_str(" | ");
                    e.push_str(&message)
                }
                None => s.view.error = Some(message),
            }
        });
        self.0.wake.notify_all();
    }
    pub fn selected(&self, m: Monitor) {
        self.update(|s| s.view.display = Some(m))
    }
    pub fn touch(&self, connected: bool) {
        self.update(|s| s.view.touch_connected = connected)
    }
    pub fn encoder(&self, name: &'static str) {
        self.log(format!("Using {name} encoder"));
        self.update(|s| s.view.encoder = Some(name))
    }
    pub fn selected_usb(&self, id: Option<String>) {
        self.update(|s| s.view.usb_serial = id)
    }
    pub fn usb(&self, status: Status) {
        self.update(|s| {
            if s.cancelled {
                return;
            }
            s.usb = status;
            if s.view.status != Status::Streaming
                && !(s.view.status == Status::Reconnecting && status == Status::WaitingForViewer)
            {
                s.view.status = status;
            }
        })
    }
    fn disconnected(&self) {
        self.update(|s| {
            s.view.output_size = None;
            s.view.stats = Statistics::default();
            s.view.encoder = None;
            if !s.cancelled {
                s.view.status = if s.usb == Status::WaitingForViewer {
                    Status::Reconnecting
                } else {
                    s.usb
                };
            }
        })
    }
}

/// Each start owns fresh state. A new worker cannot start until its predecessor has joined.
#[derive(Default)]
pub struct Engine {
    session: Session,
    worker: Option<JoinHandle<()>>,
    input: Option<crate::touch::Target>,
}
impl Engine {
    /// Bounded, best-effort notifications. Refresh snapshot after lag and filter by session ID.
    pub fn subscribe(&self) -> Receiver<Event> {
        let (tx, rx) = mpsc::sync_channel(64);
        self.session.0.subscribers.lock().unwrap().push(tx);
        rx
    }
    /// Poll separately from diagnostics. Display the code with eight digits including leading zeroes.
    pub fn pairing(&self) -> Option<crate::PairRequest> {
        self.session.gate().pending()
    }
    /// Approve only after comparing the tablet code. Stale answers have no effect.
    pub fn answer_pairing(&self, request: crate::PairRequest, allow: bool) {
        self.session.gate().answer(request, allow)
    }
    pub fn snapshot(&self) -> Snapshot {
        self.session.0.state.lock().unwrap().view.clone()
    }
    pub fn running(&self) -> bool {
        self.worker.as_ref().is_some_and(|h| !h.is_finished())
    }
    pub fn start(&mut self, config: Config) -> Result<u64> {
        self.start_on(config, [7000, 7001])
    }
    fn start_on(&mut self, config: Config, ports: [u16; 2]) -> Result<u64> {
        config.validate()?;
        if self.running() {
            return Err("session already running".into());
        }
        self.join()?;
        let id = self.snapshot().session + 1;
        let session = Session(Arc::new(Shared {
            subscribers: self.session.0.subscribers.clone(),
            ..Default::default()
        }));
        session.update(|s| {
            s.view.session = id;
            s.view.status = Status::CheckingPrerequisites
        });
        self.session = session.clone();
        let input = crate::touch::Target::new(&session);
        input.set_enabled(config.touch_enabled);
        self.input = Some(input.clone());
        let worker = thread::Builder::new()
            .name("display engine".into())
            .spawn(move || {
                match std::panic::catch_unwind(|| {
                    worker::run(&session, config, ports, input).map_err(|e| e.to_string())
                }) {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => session.failure(e),
                    Err(_) => session.failure("capture worker panicked".into()),
                }
                session.update(|s| {
                    s.cancelled = true;
                    s.view.status = if s.view.error.is_some() {
                        Status::RecoverableError
                    } else {
                        Status::Idle
                    };
                    s.view.encoder = None;
                    s.view.touch_connected = false;
                    s.view.output_size = None;
                    s.view.stats = Statistics::default();
                });
            });
        match worker {
            Ok(h) => self.worker = Some(h),
            Err(e) => {
                self.session.update(|s| {
                    s.view.status = Status::RecoverableError;
                    s.view.error = Some(e.to_string())
                });
                return Err(e.into());
            }
        }
        Ok(id)
    }
    /// Disable injection immediately, including releasing a held button.
    pub fn set_touch_enabled(&self, enabled: bool) {
        if let Some(input) = &self.input {
            input.set_enabled(enabled);
        }
    }
    pub fn request_stop(&self) {
        if self.running() && !self.session.stopped() {
            self.set_touch_enabled(false);
            self.session.cancel()
        }
    }
    fn join(&mut self) -> Result<()> {
        self.input = None;
        if let Some(h) = self.worker.take() {
            h.join().map_err(|_| "engine worker panicked")?;
        }
        Ok(())
    }
    /// Wait for cleanup. Use request_stop for a nonblocking UI action.
    pub fn stop(&mut self) -> Result<()> {
        self.request_stop();
        self.join()?;
        if let Some(e) = self.snapshot().error {
            return Err(e.into());
        }
        Ok(())
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
