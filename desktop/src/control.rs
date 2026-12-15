use crate::settings::{self, Settings};
use eframe::egui::Context;
use old_tablet_display::{self as host, Engine, Event, EventKind, Monitor, Snapshot, Status};
use std::{
    collections::VecDeque,
    fs,
    io::Write,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant, SystemTime},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Viewer {
    Install,
    Update,
    Open,
}
impl Viewer {
    fn for_version(version: Option<u64>) -> Self {
        match version {
            None => Self::Install,
            Some(v) if v < 8 => Self::Update,
            _ => Self::Open,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Install => "Install Viewer",
            Self::Update => "Update Viewer",
            Self::Open => "Open Viewer",
        }
    }
}

#[derive(Default)]
pub struct Discovery {
    pub displays: Vec<Monitor>,
    pub device: String,
    pub native_size: Option<(u32, u32)>,
    pub hint: Option<String>,
    pub devices: Vec<host::Device>,
    pub target: Option<String>,
    pub viewer: Option<Viewer>,
}

fn discover(selected: Option<String>) -> Discovery {
    let mut d = Discovery {
        displays: host::displays().unwrap_or_default(),
        ..Discovery::default()
    };
    let result = host::Adb::bundled().and_then(|adb| Ok((adb.devices()?, adb)));
    let Ok((devices, adb)) = result else {
        d.device = "ADB unavailable".into();
        d.hint =
            Some("Check tools/adb beside the app. Restore the tools folder and refresh.".into());
        return d;
    };
    let mut found = inspect(d, devices, selected, |id| adb.viewer_version(id));
    if found.viewer.is_some()
        && let Some(id) = found.target.as_deref()
        && let Ok((model, size)) = adb.tablet_info(id)
    {
        found.device = model;
        found.native_size = size;
    }
    found
}

fn inspect(
    mut d: Discovery,
    devices: Vec<host::Device>,
    selected: Option<String>,
    version: impl FnOnce(&str) -> std::io::Result<Option<u64>>,
) -> Discovery {
    d.devices = devices;
    d.target = selected.or_else(|| match d.devices.as_slice() {
        [only] => Some(only.serial.clone()),
        _ => None,
    });
    let selected = d
        .devices
        .iter()
        .find(|dev| Some(&dev.serial) == d.target.as_ref());
    let (name, hint) = match selected {
        None if d.target.is_some() => (
            "Selected tablet disconnected",
            "Reconnect it or choose another USB tablet.",
        ),
        None if d.devices.is_empty() => (
            "No tablet connected",
            "Connect a USB data cable and enable USB debugging.",
        ),
        None => (
            "Multiple devices",
            "Choose a USB tablet below before starting.",
        ),
        Some(dev) if dev.state == "unauthorized" => (
            "Authorization needed",
            "Unlock the tablet and allow USB debugging for this PC.",
        ),
        Some(dev) if dev.state != "device" => (
            "Tablet offline",
            "Unlock the tablet, reconnect the cable and refresh.",
        ),
        Some(dev) => {
            let suffix = dev
                .serial
                .chars()
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<String>();
            d.device = format!("USB tablet  ·  …{suffix}");
            match version(&dev.serial) {
                Ok(version) => {
                    let action = Viewer::for_version(version);
                    d.viewer = Some(action);
                    d.hint = Some(
                        match action {
                            Viewer::Install => {
                                "Install the viewer on this tablet to receive video."
                            }
                            Viewer::Update => "The signed viewer is available.",
                            Viewer::Open => "Open the viewer, then start the display.",
                        }
                        .into(),
                    );
                }
                Err(_) => {
                    d.hint = Some("Unlock the tablet and refresh to check the viewer.".into())
                }
            }
            return d;
        }
    };
    d.device = name.into();
    d.hint = Some(hint.into());
    d
}

pub struct Control {
    pub driver: Option<Result<host::display::Driver, String>>,
    driver_scan: Option<Receiver<Result<host::display::Driver, String>>>,
    pub driver_consent: bool,
    pub recovering: bool,
    installing: bool,
    pub pending: bool,
    pub display_feedback: Option<String>,
    pub selected: Option<String>,
    pub consent: Option<(String, Viewer)>,
    pub feedback: Option<String>,
    action: Option<Receiver<Result<String, String>>>,
    engine: Engine,
    events: Receiver<Event>,
    pub view: Snapshot,
    pub prefs: Settings,
    pub found: Discovery,
    pub error: Option<String>,
    pub logs: VecDeque<String>,
    pub save_error: Option<String>,
    file: Option<PathBuf>,
    changed: Option<Instant>,
    scan: Option<Receiver<Discovery>>,
    refresh_at: Instant,
}

impl Control {
    pub fn new() -> Self {
        let engine = Engine::default();
        let events = engine.subscribe();
        let path = settings::directory()
            .map(|p| p.join("settings.toml"))
            .map_err(|e| e.to_string());
        let loaded = path.and_then(|file| Settings::load(&file).map(|s| (file, s)));
        let (prefs, file, save_error) = match loaded {
            Ok((file, s)) => (s, Some(file), None),
            Err(e) => (
                Settings::default(),
                None,
                Some(format!("{e}. Settings are read-only. Check settings.toml.")),
            ),
        };
        Self {
            driver: None,
            driver_scan: None,
            driver_consent: false,
            recovering: false,
            installing: false,
            pending: host::display::pending(),
            display_feedback: None,
            selected: None,
            consent: None,
            feedback: None,
            action: None,
            engine,
            events,
            prefs,
            file,
            save_error,
            view: Snapshot::default(),
            logs: VecDeque::new(),
            changed: None,
            error: None,
            found: Discovery {
                displays: vec![],
                device: "Checking USB…".into(),
                ..Discovery::default()
            },
            scan: None,
            refresh_at: Instant::now(),
        }
    }
    pub fn pairing(&self) -> Option<host::PairRequest> {
        self.engine.pairing()
    }
    pub fn answer_pairing(&self, request: host::PairRequest, accept: bool) {
        self.engine.answer_pairing(request, accept)
    }
    pub fn active(&self) -> bool {
        self.engine.running()
    }
    pub fn start(&mut self) {
        if self.active() || self.busy() || self.driver_consent {
            return;
        }
        if self.found.devices.len() > 1 && self.selected.is_none() {
            self.error = Some("Select a USB tablet first.".into());
            return;
        }
        self.error = None;
        self.display_feedback = None;
        if self.prefs.auto_display && host::display::pending() {
            self.error = Some("Restore the saved display layout before starting Extend.".into());
            return;
        }
        match self.prefs.config().and_then(|mut c| {
            c.adb = host::Adb::bundled().map_err(|e| e.to_string())?;
            c.serial = self.selected.clone().or_else(|| self.found.target.clone());
            self.engine.start(c).map_err(|e| e.to_string())
        }) {
            Ok(_) => self.view = self.engine.snapshot(),
            Err(e) => self.error = Some(e),
        }
    }
    pub fn stop(&self) {
        self.engine.request_stop()
    }
    pub fn changed(&mut self) {
        self.engine.set_touch_enabled(self.prefs.touch);
        self.changed = Some(Instant::now());
    }
    pub fn save(&mut self) {
        if let Some(path) = &self.file {
            self.save_error = self.prefs.save(path).err();
        }
        self.changed = None;
    }
    pub fn refresh(&mut self) {
        self.refresh_at = Instant::now();
    }

    pub fn choose(&mut self, id: Option<String>) {
        self.selected = id;
        self.error = None;
        self.feedback = None;
        self.consent = None;
        self.found.viewer = None;
        self.found.target = None;
        self.scan = None;
        self.refresh();
    }
    pub fn busy(&self) -> bool {
        self.action.is_some()
    }
    pub fn viewer_action(&mut self, id: String, op: Viewer, ctx: Context) {
        if self.busy() || self.found.target.as_ref() != Some(&id) || self.found.viewer != Some(op) {
            return;
        }
        let (send, recv) = mpsc::sync_channel(1);
        self.action = Some(recv);
        self.feedback = None;
        std::thread::spawn(move || {
            let result = host::Adb::bundled().and_then(|adb| {
                if Viewer::for_version(adb.viewer_version(&id)?) != op {
                    return Err(std::io::Error::other(
                        "Viewer changed. Refresh before continuing.",
                    ));
                }
                match op {
                    Viewer::Open => adb
                        .open_viewer(&id)
                        .map(|_| "Viewer launch requested.".to_string()),
                    _ => adb
                        .install_viewer(&id)
                        .map(|_| "Viewer installed. Open it to continue.".to_string()),
                }
            });
            let _ = send.send(result.map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
    }
    pub fn display_action(&mut self, install: bool) {
        if self.busy() || self.active() {
            return;
        }
        if !install && !host::display::pending() {
            self.display_feedback = Some("No saved display layout to restore.".into());
            return;
        }
        self.recovering = !install;
        self.installing = install;
        let (tx, rx) = mpsc::sync_channel(1);
        self.action = Some(rx);
        let progress = if install {
            "Opening Virtual Driver Control. In Dashboard, choose Download & install."
        } else {
            "Restoring displays..."
        };
        self.display_feedback = Some(progress.into());
        std::thread::spawn(move || {
            let result = if install {
                host::display::install_driver()
                    .map(|_| "Setup closed. Refresh after installing in Virtual Driver Control.")
            } else {
                host::display::restore().map(|_| "Previous display layout restored.")
            };
            let _ = tx.send(result.map(str::to_owned).map_err(|e| e.to_string()));
        });
    }
    pub fn tick(&mut self, ctx: &Context) {
        self.pending = !self.active() && host::display::pending();
        if let Some(scan) = &self.driver_scan {
            match scan.try_recv() {
                Ok(state) => {
                    self.driver = Some(state);
                    self.driver_scan = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.driver = Some(Err("Driver check interrupted".into()));
                    self.driver_scan = None;
                }
                _ => {}
            }
        }
        if self.prefs.auto_display
            && !self.active()
            && !self.busy()
            && self.driver.is_none()
            && self.driver_scan.is_none()
        {
            let (tx, rx) = mpsc::sync_channel(1);
            self.driver_scan = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(host::display::driver().map_err(|e| e.to_string()));
                ctx.request_repaint();
            });
        }
        if let Some(rx) = &self.action {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                result => {
                    let message = match result {
                        Ok(Ok(s)) | Ok(Err(s)) => s,
                        Err(_) => "Operation interrupted. Refresh.".into(),
                    };
                    if self.recovering || self.installing {
                        self.display_feedback = Some(message);
                        self.driver = None;
                        self.recovering = false;
                        self.installing = false;
                    } else {
                        self.feedback = Some(message);
                    }
                    self.action = None;
                    self.found.viewer = None;
                    self.scan = None;
                    self.refresh();
                }
            }
        }
        if self
            .changed
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(400))
        {
            self.save()
        }
        if let Some(scan) = &self.scan {
            match scan.try_recv() {
                Ok(result) => {
                    self.found = result;
                    self.scan = None;
                    self.refresh_at = Instant::now() + Duration::from_secs(6);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.scan = None;
                    self.error = Some("Device check failed. Refresh to retry.".into());
                    self.refresh_at = Instant::now() + Duration::from_secs(10);
                }
                _ => {}
            }
        }
        if !self.busy() && self.scan.is_none() && Instant::now() >= self.refresh_at {
            let (send, recv) = mpsc::sync_channel(1);
            let ctx = ctx.clone();
            self.scan = Some(recv);
            let selected = self.selected.clone();
            std::thread::spawn(move || {
                let _ = send.send(discover(selected));
                ctx.request_repaint();
            });
        }
        self.drain();
    }
    pub fn drain(&mut self) {
        let view = self.engine.snapshot();
        if self.active() && view.usb_serial.is_some() && self.selected != view.usb_serial {
            self.choose(view.usb_serial.clone());
        }
        if view.status != self.view.status {
            self.refresh();
            self.record(format!("{:?}", view.status));
        }
        self.view = view;
        while let Ok(event) = self.events.try_recv() {
            if event.session == self.view.session
                && let EventKind::Log(line) = event.kind
            {
                self.record(line);
            }
        }
    }
    fn record(&mut self, line: String) {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let line = format!("{now}  {}", line.chars().take(512).collect::<String>());
        if self.logs.len() == 100 {
            self.logs.pop_front();
        }
        self.logs.push_back(line.clone());
        if let Some(dir) = self.file.as_ref().and_then(|p| p.parent()) {
            let _ = fs::create_dir_all(dir);
            let log = dir.join("desktop.log");
            if fs::metadata(&log).is_ok_and(|m| m.len() >= 256 * 1024)
                && fs::rename(&log, dir.join("desktop.previous.log")).is_err()
            {
                return;
            }
            if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log) {
                let _ = writeln!(f, "{line}");
            }
        }
    }
    pub fn status(&self) -> (&'static str, &str) {
        use Status::*;
        if let Some(e) = self.error.as_deref() {
            return ("Check settings", e);
        }
        match self.view.status {
            Idle => (
                "Idle",
                self.found
                    .hint
                    .as_deref()
                    .unwrap_or("Open the Android viewer, then start the display."),
            ),
            CheckingPrerequisites => ("Starting", "Checking display and USB setup…"),
            SetupRequired if self.found.viewer.is_some() => (
                "USB mapping failed",
                "Check for another app redirecting ports 7000 or 7001 on this tablet.",
            ),
            SetupRequired => (
                "Setup required",
                self.found
                    .hint
                    .as_deref()
                    .unwrap_or("Check the USB selection and port mappings in Diagnostics."),
            ),
            WaitingForUsb => (
                "Waiting for USB",
                "Connect your tablet with a USB data cable.",
            ),
            Authorizing => (
                "Allow USB debugging",
                "Unlock your tablet and accept the authorization prompt.",
            ),
            WaitingForViewer => (
                "Waiting for viewer",
                "Open Old Tablet Display on the connected tablet.",
            ),
            Streaming => ("Streaming", "Video connected"),
            Reconnecting => ("Reconnecting", "Check the USB cable and reopen the viewer."),
            Stopping => ("Stopping", "Releasing capture and touch…"),
            RecoverableError => (
                "Stopped",
                match self.view.error.as_deref() {
                    Some(e) if e.contains("bind") => {
                        "Close the CLI or another host using ports 7000 and 7001, then retry."
                    }
                    Some(e) if self.prefs.auto_display => e,
                    Some(e) if e.contains("display") || e.contains("DISPLAY") => {
                        "Refresh displays and select an active output."
                    }
                    _ => "Check Diagnostics, correct the issue and retry.",
                },
            ),
        }
    }
}
impl Drop for Control {
    fn drop(&mut self) {
        if self.changed.is_some() {
            self.save()
        }
        if let Err(e) = self.engine.stop() {
            self.record(e.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_query_the_explicit_tablet_when_multiple_are_connected() {
        let device = |s: &str| host::Device {
            serial: s.into(),
            state: "device".into(),
        };
        let devices = vec![device("left"), device("right")];
        let d = inspect(Discovery::default(), devices.clone(), None, |_| {
            panic!("ambiguous target")
        });
        assert_eq!(d.target, None);
        assert_eq!(d.viewer, None);
        let d = inspect(Discovery::default(), devices, Some("right".into()), |s| {
            assert_eq!(s, "right");
            Ok(None)
        });
        assert_eq!(d.viewer, Some(Viewer::Install));
        let d = inspect(Discovery::default(), vec![device("left")], d.target, |_| {
            panic!("wrong tablet")
        });
        assert_eq!(d.viewer, None);
        assert_eq!(d.device, "Selected tablet disconnected");
    }

    #[test]
    fn setup_hints_for_unavailable_devices() {
        for (state, label) in [
            ("", "No tablet connected"),
            ("offline", "Tablet offline"),
            ("unauthorized", "Authorization needed"),
        ] {
            let devices = if state.is_empty() {
                vec![]
            } else {
                vec![host::Device {
                    serial: "usb".into(),
                    state: state.into(),
                }]
            };
            let d = inspect(Discovery::default(), devices, None, |_| panic!("not ready"));
            assert_eq!(d.device, label);
            assert!(d.viewer.is_none());
            assert!(d.hint.is_some());
        }
    }

    #[test]
    fn viewer_actions_never_downgrade() {
        assert_eq!(Viewer::for_version(None), Viewer::Install);
        assert_eq!(Viewer::for_version(Some(1)), Viewer::Update);
        assert_eq!(Viewer::for_version(Some(2)), Viewer::Update);
        assert_eq!(Viewer::for_version(Some(3)), Viewer::Update);
        assert_eq!(Viewer::for_version(Some(4)), Viewer::Update);
        assert_eq!(Viewer::for_version(Some(5)), Viewer::Update);
        assert_eq!(Viewer::for_version(Some(6)), Viewer::Update);
        assert_eq!(Viewer::for_version(Some(7)), Viewer::Update);
        assert_eq!(Viewer::for_version(Some(8)), Viewer::Open);
    }
}
