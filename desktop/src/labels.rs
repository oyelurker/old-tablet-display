use old_tablet_display::Monitor;
use std::time::{Duration, Instant};
use windows::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::*},
    core::{HSTRING, w},
};

// Owned by the UI thread. Windows dispatches painting via the existing event loop.
pub struct Labels {
    windows: Vec<HWND>,
    until: Instant,
}
impl Labels {
    pub fn show(monitors: &[Monitor]) -> windows::core::Result<Self> {
        let mut labels = Self {
            windows: Vec::new(),
            until: Instant::now() + Duration::from_secs(3),
        };
        for m in monitors {
            let r = m.bounds;
            let text = HSTRING::from(format!(
                "DISPLAY{}    |    {} x {}",
                m.number,
                r.right - r.left,
                r.bottom - r.top
            ));
            // STATIC with SS_CENTER and SS_CENTERIMAGE.
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                    w!("STATIC"),
                    &text,
                    WS_POPUP | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(0x201),
                    (r.left + r.right) / 2 - 140,
                    (r.top + r.bottom) / 2 - 40,
                    280,
                    80,
                    None,
                    None,
                    None,
                    None,
                )?
            };
            labels.windows.push(hwnd);
        }
        Ok(labels)
    }
    pub fn expired(&self) -> bool {
        Instant::now() >= self.until
    }
}
impl Drop for Labels {
    fn drop(&mut self) {
        for hwnd in self.windows.drain(..) {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }
}
