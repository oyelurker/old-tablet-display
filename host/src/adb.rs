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

    /// Optional presentation metadata for an already selected, authorized device.
    pub fn tablet_info(&self, id: &str) -> io::Result<(String, Option<(u32, u32)>)> {
        let info = self.run(
            &Session::default(),
            &["-s", id, "shell", "getprop ro.product.model; wm size"],
        )?;
        let model = info.lines().next().unwrap_or_default().trim();
        let name = match model {
            "SM-T515" => "Galaxy Tab A",
            "" => "USB tablet",
            other => other,
        };
        Ok((
            name.chars().filter(|c| !c.is_control()).take(36).collect(),
            physical_size(&info),
        ))
    }

    pub fn viewer_version(&self, id: &str) -> io::Result<Option<u64>> {
        let session = Session::default();
        let path = self.run(
            &session,
            &[
                "-s",
                id,
                "shell",
                "pm",
                "list",
                "packages",
                "org.oldtabletdisplay.viewer",
            ],
        )?;
        if !path
            .lines()
            .any(|l| l.trim() == "package:org.oldtabletdisplay.viewer")
        {
            if path.lines().all(|l| l.starts_with("package:")) {
                return Ok(None);
            }
            return Err(io::Error::other("Package manager unavailable"));
        }
        let info = self.run(
            &session,
            &[
                "-s",
                id,
                "shell",
                "dumpsys",
                "package",
                "org.oldtabletdisplay.viewer",
            ],
        )?;
        parse_version(&info).map(Some)
    }
    pub fn open_viewer(&self, id: &str) -> io::Result<()> {
        let result = self.run(
            &Session::default(),
            &[
                "-s",
                id,
                "shell",
                "am",
                "start",
                "-n",
                "org.oldtabletdisplay.viewer/.MainActivity",
            ],
        )?;
        if result.contains("Error") || result.contains("Exception") {
            return Err(io::Error::other(
                "Unlock the tablet and open Old Tablet Display manually.",
            ));
        }
        Ok(())
    }
    pub fn install_viewer(&self, id: &str) -> io::Result<()> {
        let apk = std::env::current_exe()?
            .with_file_name("tools")
            .join("viewer.apk");
        let path = apk.to_str().filter(|_| apk.is_file()).ok_or_else(|| {
            io::Error::other("Missing tools/viewer.apk. Run desktop/stage.py again.")
        })?;
        let result = self.run(&Session::default(), &["-s", id, "install", "-r", path]);
        if result
            .as_ref()
            .is_ok_and(|s| s.lines().any(|line| line.trim() == "Success"))
        {
            return Ok(());
        }
        let msg = match result {
            Ok(s) => s,
            Err(e) => e.to_string(),
        };
        Err(io::Error::other(install_hint(&msg)))
    }
    pub(crate) fn landscape(
        &self,
        session: &Session,
        serial: &mut Option<String>,
    ) -> crate::Result<(u32, u32)> {
        let devices = self.list(session)?;
        select(&devices, serial)
            .map_err(|_| "Select and authorize a connected USB tablet for Extend")?;
        let id = serial.as_deref().ok_or("No USB tablet selected")?;
        let text = self.run(session, &["-s", id, "shell", "wm", "size"])?;
        physical_size(&text).ok_or_else(|| "Cannot determine tablet physical size".into())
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
        let timeout = if args.get(2) == Some(&"install") {
            90
        } else {
            8
        };
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None)
                    if start.elapsed() < Duration::from_secs(timeout)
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

fn physical_size(text: &str) -> Option<(u32, u32)> {
    let (x, y) = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("Physical size:"))?
        .trim()
        .split_once('x')?;
    let (x, y) = (x.parse::<u32>().ok()?, y.parse::<u32>().ok()?);
    (x.min(y) >= 2 && x.max(y) <= 16384).then_some((x.max(y), x.min(y)))
}
#[test]
fn landscape_ignores_android_override() {
    assert_eq!(
        physical_size("Physical size: 1200x1920\r\nOverride size: 800x1280"),
        Some((1920, 1200))
    );
    assert_eq!(physical_size("Override size: 0x0"), None);
}

fn parse_version(info: &str) -> io::Result<u64> {
    info.split_whitespace()
        .find_map(|s| s.strip_prefix("versionCode=")?.parse().ok())
        .ok_or_else(|| io::Error::other("Cannot read viewer version"))
}

fn install_hint(msg: &str) -> &'static str {
    if msg.contains("UPDATE_INCOMPATIBLE")
        || msg.contains("signatures")
        || msg.contains("INCONSISTENT_CERTIFICATES")
    {
        "Signing key mismatch. For a debug build, uninstall the old viewer on the tablet once, then refresh and install. Uninstalling deletes viewer data. No app or data was removed."
    } else if msg.contains("VERSION_DOWNGRADE") {
        "A newer viewer is installed. Refresh and open it."
    } else if msg.contains("INSUFFICIENT_STORAGE") {
        "Free storage on the tablet and try again."
    } else {
        "Installation could not be confirmed. Unlock the tablet, allow USB installation, then refresh."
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
                    let id = serial.as_deref().unwrap();
                    if args.first() == Some(&"--no-rebind") {
                        if session.stopped() {
                            return Err(io::ErrorKind::Interrupted.into());
                        }
                        // ADB can create the mapping before its process exits. Let that
                        // bounded command finish so Stop knows which ports we own.
                        reverse(&Session::default(), id, args)
                    } else {
                        reverse(&session, id, args)
                    }
                }) {
                    Ok(()) => Status::WaitingForViewer,
                    Err(_) => {
                        if !session.stopped() && previous != Some(Status::SetupRequired) {
                            session.log("USB mapping failed. Check for another app using ports 7000 or 7001.")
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
            session.selected_usb(serial.clone());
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
        if reconcile(&mut owned, true, |args| reverse(&cleanup, &id, args)).is_err() {
            session.log("Could not confirm USB cleanup. Reconnect the tablet.")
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
    fn stop_between_port_creations_cleans_up_first_mapping() {
        let mut owned = [false; 2];
        let result = reconcile(&mut owned, false, |args| match args {
            ["--list"] | ["--no-rebind", "tcp:7000", "tcp:7000"] => Ok(String::new()),
            _ => Err(io::ErrorKind::Interrupted.into()),
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
        assert_eq!(owned, [true, false]);
        reconcile(&mut owned, true, |args| match args {
            ["--list"] => Ok("Usb tcp:7000 tcp:7000".into()),
            ["--remove", "tcp:7000"] => Ok(String::new()),
            _ => panic!("unexpected cleanup {args:?}"),
        })
        .unwrap();
        assert_eq!(owned, [false, false]);
    }

    #[test]
    fn package_version_and_conflict() {
        assert_eq!(parse_version("  versionCode=12 minSdk=21").unwrap(), 12);
        assert!(parse_version("unknown package").is_err());
        assert!(
            install_hint("Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE]").contains("Signing key")
        );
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
