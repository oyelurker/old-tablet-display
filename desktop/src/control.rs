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

pub struct Discovery {
    pub displays: Vec<Monitor>,
    pub device: String,
    pub hint: Option<String>,
}

fn discover() -> Discovery {
    let displays = host::displays().map_err(|e| e.to_string());
    let (device, mut hint) = match host::devices() {
        Err(_) => (
            "ADB unavailable".into(),
            Some("Install Android Platform Tools and put adb on PATH. Then refresh.".into()),
        ),
        Ok(devices) => match devices.as_slice() {
            [] => (
                "No tablet connected".into(),
                Some("Connect a USB data cable and enable USB debugging.".into()),
            ),
            [device] if device.state == "device" => {
                let suffix = device
                    .serial
                    .chars()
                    .rev()
                    .take(4)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>();
                (format!("USB tablet  ·  …{suffix}"), None)
            }
            [device] if device.state == "unauthorized" => (
                "Authorization needed".into(),
                Some("Unlock the tablet and allow USB debugging.".into()),
            ),
            [_] => (
                "Tablet offline".into(),
                Some("Reconnect the USB cable and unlock the tablet.".into()),
            ),
            _ => (
                "Multiple devices".into(),
                Some("Connect just one USB tablet for this version.".into()),
            ),
        },
    };
    if displays.as_ref().is_err() || displays.as_ref().is_ok_and(Vec::is_empty) {
        hint = Some("No active display found. Check Windows display settings and refresh.".into());
    }
    Discovery {
        displays: displays.unwrap_or_default(),
        device,
        hint,
    }
}

pub struct Control {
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
                hint: None,
            },
            scan: None,
            refresh_at: Instant::now(),
        }
    }
    pub fn active(&self) -> bool {
        self.engine.running()
    }
    pub fn start(&mut self) {
        if self.active() {
            return;
        }
        self.error = None;
        match self
            .prefs
            .config()
            .and_then(|c| self.engine.start(c).map_err(|e| e.to_string()))
        {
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
    pub fn tick(&mut self, ctx: &Context) {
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
        if self.scan.is_none() && Instant::now() >= self.refresh_at {
            let (send, recv) = mpsc::sync_channel(1);
            let ctx = ctx.clone();
            self.scan = Some(recv);
            std::thread::spawn(move || {
                let _ = send.send(discover());
                ctx.request_repaint();
            });
        }
        self.drain();
    }
    pub fn drain(&mut self) {
        let view = self.engine.snapshot();
        if view.status != self.view.status {
            self.refresh();
            self.record(format!("{:?}", view.status));
        }
        self.view = view;
        while let Ok(event) = self.events.try_recv() {
            if event.session == self.view.session
                && let EventKind::Log(line) = event.kind
            {
                // Keep ADB text with potentially identifying device data out of logs.
                if !line.starts_with("Waiting for USB tablet") {
                    self.record(line);
                }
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
            SetupRequired => (
                "Setup required",
                self.found
                    .hint
                    .as_deref()
                    .unwrap_or("Check adb on PATH and connect one USB tablet."),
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
