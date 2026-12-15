use eframe::egui::IconData;

use std::sync::mpsc::{Receiver, sync_channel};
use tray_icon::{
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use windows::{
    Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*},
    core::{HSTRING, w},
};

// winit normally applies the suggested WM_DPICHANGED rectangle even for
// non-resizable windows. Keep this HWND's launch scale while crossing screens.
// No process-wide DPI changes: capture and touch still use physical coordinates.
unsafe extern "system" fn fixed_frame(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    match msg {
        WM_DPICHANGED => return LRESULT(0),
        WM_SYSCOMMAND if matches!(w.0 as u32 & 0xfff0, SC_MAXIMIZE | SC_SIZE) => return LRESULT(0),
        WM_NCDESTROY => unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(fixed_frame), id);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

pub const CORNER_RADIUS: f32 = 16.0;

#[derive(Default)]
pub struct Outline(Option<(i32, i32, i32)>);

impl Outline {
    pub fn sync(&mut self, ctx: &eframe::egui::Context, frame: &eframe::Frame) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return;
        };
        let hwnd = HWND(win.hwnd.get() as *mut _);
        let mut bounds = RECT::default();
        unsafe {
            if IsIconic(hwnd).as_bool() || GetWindowRect(hwnd, &mut bounds).is_err() {
                return;
            }
            if self.0.is_none() {
                let _ = windows::Win32::UI::Shell::SetWindowSubclass(hwnd, Some(fixed_frame), 1, 0);
            }
            let w = bounds.right - bounds.left;
            let h = bounds.bottom - bounds.top;
            let diameter = if IsZoomed(hwnd).as_bool() {
                0
            } else {
                (2. * CORNER_RADIUS * ctx.pixels_per_point()).round() as i32
            };
            let key = (w, h, diameter);
            if self.0 == Some(key) || w <= 0 || h <= 0 {
                return;
            }
            let region = if diameter == 0 {
                None
            } else {
                let mask = CreateRoundRectRgn(0, 0, w + 1, h + 1, diameter, diameter);
                if mask.is_invalid() {
                    return;
                }
                Some(mask)
            };
            // Windows takes ownership on success. The cutouts also exclude pointer hits.
            if SetWindowRgn(hwnd, region, true) != 0 {
                self.0 = Some(key);
            } else if let Some(mask) = region {
                let _ = DeleteObject(mask.into());
            }
        }
    }
}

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
pub struct Instance(HANDLE, HANDLE);
impl Instance {
    pub fn claim() -> windows::core::Result<Option<Self>> {
        unsafe {
            let open = CreateEventW(None, false, false, w!("Local\\OldTabletDisplay.Open.v1"))?;
            let existing = GetLastError() == ERROR_ALREADY_EXISTS;
            let mut event = Self(open, HANDLE::default());
            if existing {
                SetEvent(event.0)?;
                wake_window();
                return Ok(None);
            }
            event.1 = CreateEventW(
                None,
                false,
                false,
                w!("Local\\OldTabletDisplay.SetupExit.v1"),
            )?;
            Ok(Some(event))
        }
    }
    // While the graphics window is closed, keep the tray on its owning
    // thread. Wake on a new instance or a menu message and sample status
    // once a second so Stop remains available during reconnects.
    pub fn wait(&self) -> windows::core::Result<bool> {
        unsafe {
            let result = MsgWaitForMultipleObjectsEx(
                Some(&[self.0]),
                1000,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if result == WAIT_FAILED {
                return Err(windows::core::Error::from_thread());
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            Ok(result == WAIT_OBJECT_0)
        }
    }
    pub fn setup_exit(&self) -> bool {
        unsafe { WaitForSingleObject(self.1, 0) == WAIT_OBJECT_0 }
    }
    pub fn requested(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            if !self.1.is_invalid() {
                let _ = CloseHandle(self.1);
            }
            let _ = CloseHandle(self.0);
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Command {
    Open,
    Start,
    Stop,
    Restore,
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
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let open = MenuItem::with_id("open", "Open", true, None);
        let start = MenuItem::with_id("start", "Start Display", true, None);
        let stop = MenuItem::with_id("stop", "Stop Display", false, None);
        let restore = MenuItem::with_id("restore", "Restore Displays", true, None);
        let exit = MenuItem::with_id("exit", "Exit", true, None);
        let menu = Menu::with_items(&[&open, &start, &stop, &restore, &exit])?;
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
            }
        }));
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            let command = match e.id.0.as_str() {
                "open" => Command::Open,
                "start" => Command::Start,
                "stop" => Command::Stop,
                "restore" => Command::Restore,
                "exit" => Command::Exit,
                _ => return,
            };
            let _ = tx.try_send(command);
            wake_window();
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
