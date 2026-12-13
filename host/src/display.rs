use crate::Result;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::{Devices::Display::*, System::Console::*, UI::HiDpi::*};

static STOP: AtomicBool = AtomicBool::new(false);

pub fn set_thread_dpi_awareness() -> std::io::Result<()> {
    // Windows may have already fixed the process default. Capture and touch
    // each need the per-monitor context to use physical display coordinates.
    let previous =
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if previous.0.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

pub fn stopping() -> bool {
    STOP.load(Ordering::Relaxed)
}

// Leave capture teardown and display changes on the main thread.
unsafe extern "system" fn on_control(event: u32) -> windows::core::BOOL {
    let handled = matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT);
    if handled {
        STOP.store(true, Ordering::Relaxed);
    }
    handled.into()
}

fn apply(topology: SET_DISPLAY_CONFIG_FLAGS) -> std::io::Result<()> {
    let code = unsafe { SetDisplayConfig(None, None, SDC_APPLY | topology) };
    if code != 0 {
        return Err(std::io::Error::from_raw_os_error(code));
    }
    Ok(())
}

pub struct Extended;

impl Extended {
    pub fn start() -> Result<Self> {
        unsafe { SetConsoleCtrlHandler(Some(on_control), true) }
            .map_err(|e| format!("Cannot register Ctrl+C handler: {e}"))?;
        apply(SDC_TOPOLOGY_EXTEND).map_err(|e| format!("Cannot extend desktop: {e}"))?;
        eprintln!("Extended desktop enabled. Ctrl+C will switch to PC screen only.");
        Ok(Self)
    }
}

impl Drop for Extended {
    fn drop(&mut self) {
        if let Err(e) = apply(SDC_TOPOLOGY_INTERNAL) {
            eprintln!("Cannot switch to PC screen only: {e}. Use Win+P.");
        }
    }
}
