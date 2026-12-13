use windows::Win32::{Devices::Display::*, UI::HiDpi::*};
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

fn apply(topology: SET_DISPLAY_CONFIG_FLAGS) -> std::io::Result<()> {
    let code = unsafe { SetDisplayConfig(None, None, SDC_APPLY | topology) };
    if code != 0 {
        return Err(std::io::Error::from_raw_os_error(code));
    }
    Ok(())
}

pub struct Extended(crate::Session);
impl Extended {
    pub fn start(session: &crate::Session) -> crate::Result<Self> {
        apply(SDC_TOPOLOGY_EXTEND).map_err(|e| format!("Cannot extend desktop: {e}"))?;
        session.log("Extended desktop enabled. Stopping will switch to PC screen only.");
        Ok(Self(session.clone()))
    }
}
impl Drop for Extended {
    fn drop(&mut self) {
        if let Err(e) = apply(SDC_TOPOLOGY_INTERNAL) {
            self.0
                .failure(format!("Cannot switch to PC screen only: {e}. Use Win+P."));
        }
    }
}
