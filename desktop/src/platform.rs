use eframe::egui::{Context, IconData};

use std::sync::mpsc::{Receiver, sync_channel};
use tray_icon::{
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use windows::{
    Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*},
    core::{HSTRING, w},
};

pub fn icon() -> IconData {
    let pixels = image::load_from_memory_with_format(
        include_bytes!("../../assets/windows/app.ico"),
        image::ImageFormat::Ico,
    )
    .unwrap()
    .into_rgba8();
    IconData {
        width: pixels.width(),
        height: pixels.height(),
        rgba: pixels.into_raw(),
    }
}

// A hidden wgpu window may not receive redraws. Restore it before asking
// egui to drain commands. Only the UI thread changes streaming state.
fn wake_window() {
    unsafe {
        if let Ok(hwnd) = FindWindowW(w!("Window Class"), w!("Old Tablet Display")) {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

// An auto-reset event also queues an Open if a second launch races startup.
pub struct Instance(HANDLE);
impl Instance {
    pub fn claim() -> windows::core::Result<Option<Self>> {
        unsafe {
            let event = Self(CreateEventW(
                None,
                false,
                false,
                w!("Local\\OldTabletDisplay.Open.v1"),
            )?);
            if GetLastError() == ERROR_ALREADY_EXISTS {
                SetEvent(event.0)?;
                wake_window();
                return Ok(None);
            }
            Ok(Some(event))
        }
    }
    pub fn requested(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Command {
    Open,
    Start,
    Stop,
    Exit,
}

pub struct Tray {
    _icon: TrayIcon,
    pub actions: Receiver<Command>,
    start: MenuItem,
    stop: MenuItem,
    active: bool,
}
impl Tray {
    pub fn new(ctx: &Context) -> Result<Self, Box<dyn std::error::Error>> {
        let open = MenuItem::with_id("open", "Open", true, None);
        let start = MenuItem::with_id("start", "Start Display", true, None);
        let stop = MenuItem::with_id("stop", "Stop Display", false, None);
        let exit = MenuItem::with_id("exit", "Exit", true, None);
        let menu = Menu::with_items(&[&open, &start, &stop, &exit])?;
        let pixels = image::load_from_memory_with_format(
            include_bytes!("../../assets/windows/tray.ico"),
            image::ImageFormat::Ico,
        )?
        .into_rgba8();
        let (w, h) = pixels.dimensions();
        let icon = TrayIconBuilder::new()
            .with_tooltip("Old Tablet Display")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_icon(tray_icon::Icon::from_rgba(pixels.into_raw(), w, h)?)
            .build()?;
        let (tx, actions) = sync_channel(32);
        let wake = ctx.clone();
        let clicks = tx.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if matches!(
                e,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = clicks.try_send(Command::Open);
                wake_window();
                wake.request_repaint();
            }
        }));
        let wake = ctx.clone();
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            let command = match e.id.0.as_str() {
                "open" => Command::Open,
                "start" => Command::Start,
                "stop" => Command::Stop,
                "exit" => Command::Exit,
                _ => return,
            };
            let _ = tx.try_send(command);
            wake_window();
            wake.request_repaint();
        }));
        Ok(Self {
            _icon: icon,
            actions,
            start,
            stop,
            active: false,
        })
    }
    pub fn set_active(&mut self, active: bool) {
        if self.active != active {
            self.start.set_enabled(!active);
            self.stop.set_enabled(active);
            self.active = active;
        }
    }
}

pub fn error(message: &str) {
    unsafe {
        let _ = MessageBoxW(
            None,
            &HSTRING::from(message),
            w!("Old Tablet Display"),
            MB_ICONERROR | MB_OK,
        );
    }
}
