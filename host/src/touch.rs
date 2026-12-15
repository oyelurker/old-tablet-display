use std::{
    io::{self, Read},
    net::TcpListener,
    sync::{Arc, Mutex},
};
use windows::Win32::{
    Foundation::RECT,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

#[derive(Default)]
struct State {
    session: crate::Session,
    bounds: Option<RECT>,
    lease: Option<crate::pairing::Lease>,
    pressed: bool,
    disabled: bool,
}

#[derive(Default, Clone)]
pub struct Target(Arc<Mutex<State>>);

pub struct Active<'a>(&'a Target);

impl Target {
    pub fn new(session: &crate::Session) -> Self {
        Self(Arc::new(Mutex::new(State {
            session: session.clone(),
            ..Default::default()
        })))
    }
    pub fn set_enabled(&self, enabled: bool) {
        let mut state = self.0.lock().unwrap();
        state.disabled = !enabled;
        if !enabled {
            state.release();
        }
    }
    pub fn activate(&self, bounds: RECT, lease: crate::pairing::Lease) -> Active<'_> {
        let mut state = self.0.lock().unwrap();
        state.bounds = Some(bounds);
        state.lease = Some(lease);
        Active(self)
    }
}

impl Drop for Active<'_> {
    fn drop(&mut self) {
        let mut state = self.0.0.lock().unwrap();
        state.bounds = None;
        state.lease = None;
        state.release();
    }
}

// RECT ends are exclusive. Aim at the center of the target pixel's
// 16-bit bin so Windows' floor(abs * extent / 65536) recovers that pixel.
fn axis(norm: u16, start: i32, end: i32, origin: i32, extent: i32) -> i32 {
    let pixel =
        i64::from(start - origin) + (i64::from(norm) * i64::from(end - start - 1) + 32767) / 65535;
    (((2 * pixel + 1) * 32768) / i64::from(extent)).clamp(0, 65535) as i32
}

// Exercise the complete touch path in stream tests without sending input to Windows.
#[cfg(test)]
pub static TEST_BUTTON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
fn inject(_: i32, _: i32, flags: MOUSE_EVENT_FLAGS) -> io::Result<()> {
    use std::sync::atomic::Ordering;
    if flags.contains(MOUSEEVENTF_LEFTDOWN) {
        TEST_BUTTON.store(true, Ordering::SeqCst)
    }
    if flags.contains(MOUSEEVENTF_LEFTUP) {
        TEST_BUTTON.store(false, Ordering::SeqCst)
    }
    Ok(())
}

#[cfg(not(test))]
fn inject(dx: i32, dy: i32, flags: MOUSE_EVENT_FLAGS) -> io::Result<()> {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    if unsafe { SendInput(&[input], size_of::<INPUT>() as i32) } != 1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl State {
    fn release(&mut self) {
        if self.pressed {
            match inject(0, 0, MOUSEEVENTF_LEFTUP) {
                Ok(()) => self.pressed = false,
                Err(e) => self.session.failure(format!("Mouse release failed: {e}")),
            }
        }
    }

    fn packet(&mut self, [action, pointer, xh, xl, yh, yl]: [u8; 6]) -> io::Result<()> {
        let Some(r) = self.bounds else { return Ok(()) };
        if self.disabled || pointer != 0 {
            return Ok(());
        }
        let button = match action {
            0 if !self.pressed => MOUSEEVENTF_LEFTDOWN,
            1 if self.pressed => MOUSE_EVENT_FLAGS(0),
            2 if self.pressed => MOUSEEVENTF_LEFTUP,
            3 => {
                self.release();
                return Ok(());
            }
            _ => return Ok(()),
        };
        let (left, top, width, height) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        if width <= 0 || height <= 0 {
            return Err(io::Error::other("invalid virtual screen"));
        }
        let x = axis(u16::from_be_bytes([xh, xl]), r.left, r.right, left, width);
        let y = axis(u16::from_be_bytes([yh, yl]), r.top, r.bottom, top, height);
        inject(
            x,
            y,
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK | button,
        )?;
        self.pressed = action != 2;
        Ok(())
    }
}

pub fn listen(
    listener: TcpListener,
    target: Target,
    session: &crate::Session,
    tls: Arc<rustls::ServerConfig>,
) {
    loop {
        let socket = match crate::accept(&listener, session) {
            Ok(Some(socket)) => socket,
            Ok(None) => break,
            Err(e) => {
                session.failure(format!("Touch accept failed: {e}"));
                break;
            }
        };
        let Some(lease) = target.0.lock().unwrap().lease.clone() else {
            continue;
        };
        let Ok(mut socket) = crate::pairing::open(socket, tls.clone(), b'T') else {
            continue;
        };
        if lease.authenticate(&mut socket).is_err() {
            continue;
        }
        session.touch(true);
        session.log("Touch connected");
        let result = (|| -> io::Result<()> {
            socket
                .sock
                .set_read_timeout(Some(std::time::Duration::from_millis(100)))?;
            let mut packet = [0; 6];
            let mut offset = 0;
            while !session.stopped()
                && target
                    .0
                    .lock()
                    .unwrap()
                    .lease
                    .as_ref()
                    .is_some_and(|l| l.same(&lease))
            {
                match socket.read(&mut packet[offset..]) {
                    Ok(0) => break,
                    Ok(n) => {
                        offset += n;
                        if offset == packet.len() {
                            let mut state = target.0.lock().unwrap();
                            if !state.lease.as_ref().is_some_and(|l| l.same(&lease)) {
                                break;
                            }
                            state.packet(packet)?;
                            offset = 0;
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                        ) =>
                    {
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            }
            Ok(())
        })();
        target.0.lock().unwrap().release();
        session.touch(false);
        if result.is_err() {
            session.log("Touch disconnected");
        }
    }
    target.0.lock().unwrap().release();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_round_trip() {
        for (start, size, origin, extent) in [
            (-1920, 1920, -1920, 4480),
            (2560, 1920, 0, 4480),
            (-1200, 1200, -1200, 2640),
            (0, 1440, -1200, 2640),
            (120, 1200, 0, 1440),
            (0, 1920, 0, 1920),
        ] {
            for pixel in 0..size {
                let norm = ((pixel * 65535 + (size - 1) / 2) / (size - 1)) as u16;
                let abs = axis(norm, start, start + size, origin, extent);
                assert_eq!(origin + abs * extent / 65536, start + pixel);
            }
        }
    }
}
