use crate::{Session, Status};
use std::{
    io,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub serial: String,
    pub state: String,
}

pub fn devices() -> io::Result<Vec<Device>> {
    Adb::default().devices()
}

#[derive(Clone, Debug)]
pub struct Adb(std::path::PathBuf);
impl Default for Adb {
    fn default() -> Self {
        Self("adb".into())
    }
}

fn parse_devices(list: &str) -> Vec<Device> {
    list.lines()
        .skip_while(|line| !line.starts_with("List of devices attached"))
        .skip(1)
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let serial = parts.next()?;
            // Exclude emulator, TCP and mDNS transports from USB setup.
            if serial.starts_with("emulator-")
                || serial.contains(':')
                || serial.contains("_adb-tls-connect")
            {
                return None;
            }
            Some(Device {
                serial: serial.into(),
                state: parts.next()?.into(),
            })
        })
        .collect()
}

impl Adb {
    pub fn bundled() -> io::Result<Self> {
        let exe = std::env::current_exe()?;
        Ok(Self(exe.with_file_name("tools").join("adb/adb.exe")))
    }
    pub fn devices(&self) -> io::Result<Vec<Device>> {
        self.list(&Session::default())
    }
    fn list(&self, s: &Session) -> io::Result<Vec<Device>> {
        Ok(parse_devices(&self.run(s, &["devices"])?))
    }
    fn run(&self, session: &Session, args: &[&str]) -> io::Result<String> {
        if session.stopped() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "session stopped",
            ));
        }
        let mut child = Command::new(&self.0)
            .creation_flags(0x08000000)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        // Drain both pipes concurrently so verbose clients cannot block on a full pipe.
        fn drain(
            mut pipe: impl std::io::Read + Send + 'static,
        ) -> std::thread::JoinHandle<io::Result<String>> {
            std::thread::spawn(move || {
                let mut bytes = Vec::new();
                pipe.read_to_end(&mut bytes)?;
                Ok(String::from_utf8_lossy(&bytes).trim().to_string())
            })
        }
        let out = drain(child.stdout.take().unwrap());
        let err = drain(child.stderr.take().unwrap());
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None)
                    if start.elapsed() < Duration::from_secs(8)
                        && !session.wait(Duration::from_millis(40)) =>
                {
                    continue;
                }
                result => {
                    let kill = child.kill();
                    child.wait()?;
                    kill?;
                    result?;
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "adb cancelled or timed out",
                    ));
                }
            }
        }

        let status = child.wait()?;
        let out = out.join().map_err(|_| io::Error::other("adb stdout"))??;
        let err = err.join().map_err(|_| io::Error::other("adb stderr"))??;
        if !status.success() {
            return Err(io::Error::other(format!("{out} {err}")));
        }
        Ok(out)
    }
}

const PORTS: [&str; 2] = ["tcp:7000", "tcp:7001"];
fn mapping<'a>(list: &'a str, port: &str) -> Option<&'a str> {
    list.lines().find_map(|line| {
        let mut cols = line.split_whitespace().rev();
        let dst = cols.next()?;
        (cols.next()? == port).then_some(dst)
    })
}

fn reconcile(
    owned: &mut [bool; 2],
    cleanup: bool,
    mut run: impl FnMut(&[&str]) -> io::Result<String>,
) -> io::Result<()> {
    let list = run(&["--list"])?;
    for (i, port) in PORTS.into_iter().enumerate() {
        let current = mapping(&list, port);
        if current != Some(port) {
            owned[i] = false
        }
        if cleanup {
            if owned[i] {
                run(&["--remove", port])?;
                owned[i] = false
            }
        } else if current.is_none() {
            run(&["--no-rebind", port, port])?;
            owned[i] = true;
        } else if current != Some(port) {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                format!("{port} already redirected by another app"),
            ));
        }
    }
    Ok(())
}

fn select(devices: &[Device], serial: &mut Option<String>) -> Result<(), Status> {
    if serial.is_none() {
        match devices {
            [] => return Err(Status::WaitingForUsb),
            [d] => *serial = Some(d.serial.clone()),
            _ => return Err(Status::SetupRequired),
        }
    }
    let mut matches = devices
        .iter()
        .filter(|d| Some(&d.serial) == serial.as_ref());
    let device = matches.next().ok_or(Status::WaitingForUsb)?;
    if matches.next().is_some() {
        return Err(Status::SetupRequired);
    }
    match device.state.as_str() {
        "device" => Ok(()),
        "unauthorized" => Err(Status::Authorizing),
        _ => Err(Status::WaitingForUsb),
    }
}

pub fn watch(session: Session, adb: Adb, mut serial: Option<String>) {
    let mut previous = None;
    let mut owned = [false; 2];
    let reverse = |s: &Session, id: &str, args: &[&str]| {
        let mut cmd = vec!["-s", id, "reverse"];
        cmd.extend_from_slice(args);
        adb.run(s, &cmd)
    };
    while !session.stopped() {
        let status = match adb.list(&session) {
            Err(_) => Status::SetupRequired,
            Ok(devices) => match select(&devices, &mut serial) {
                Err(state) => {
                    owned = [false; 2];
                    state
                }
                Ok(()) => match reconcile(&mut owned, false, |args| {
                    reverse(&session, serial.as_deref().unwrap(), args)
                }) {
                    Ok(()) => Status::WaitingForViewer,
                    Err(e) => {
                        if previous != Some(Status::SetupRequired) {
                            session.log(format!("USB mapping failed: {e}"))
                        }
                        Status::SetupRequired
                    }
                },
            },
        };
        if session.stopped() {
            break;
        }
        if previous != Some(status) {
            session.usb(status);
            session.log(format!("USB: {status:?}"));
            previous = Some(status);
        }
        session.wait(Duration::from_secs(2));
    }
    if let Some(id) = serial
        && owned.contains(&true)
    {
        let cleanup = Session::default();
        if let Err(e) = reconcile(&mut owned, true, |args| reverse(&cleanup, &id, args)) {
            session.log(format!("USB cleanup skipped: {e}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn select_one_usb_and_never_switch_on_replug() {
        let list = parse_devices(
            "List of devices attached\nemulator-5554 device\nlocalhost:123 device\none unauthorized\ntwo device\n",
        );
        assert_eq!(list.len(), 2);
        let mut id = None;
        assert_eq!(select(&list, &mut id), Err(Status::SetupRequired));
        assert_eq!(select(&list[..1], &mut id), Err(Status::Authorizing));
        assert_eq!(select(&list[1..], &mut id), Err(Status::WaitingForUsb));
        assert_eq!(
            select(
                &parse_devices("List of devices attached\none offline"),
                &mut id
            ),
            Err(Status::WaitingForUsb)
        );
        assert!(
            select(
                &parse_devices("List of devices attached\none device"),
                &mut id
            )
            .is_ok()
        );
    }
    #[test]
    fn borrow_existing_mapping_and_remove_only_owned() {
        let mut owned = [false; 2];
        reconcile(&mut owned, false, |a| {
            if a == ["--list"] {
                return Ok("Usb tcp:7000 tcp:7000".into());
            }
            assert_eq!(a, ["--no-rebind", "tcp:7001", "tcp:7001"]);
            Ok(String::new())
        })
        .unwrap();
        assert_eq!(owned, [false, true]);
        reconcile(&mut owned, true, |a| {
            if a == ["--list"] {
                return Ok("Usb tcp:7000 tcp:7000\nUsb tcp:7001 tcp:7001".into());
            }
            assert_eq!(a, ["--remove", "tcp:7001"]);
            Ok(String::new())
        })
        .unwrap();
        assert_eq!(owned, [false, false]);
    }
    #[test]
    fn protect_changed_mapping() {
        let mut owned = [true, false];
        for cleanup in [false, true] {
            let result = reconcile(&mut owned, cleanup, |a| {
                assert_eq!(a, ["--list"]);
                Ok("Usb tcp:7000 tcp:9000".into())
            });
            assert_eq!(result.is_ok(), cleanup);
        }
    }
}
