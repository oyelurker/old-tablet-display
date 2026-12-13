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
    let list = run(&Session::default(), &["devices"])?;
    Ok(list
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            Some(Device {
                serial: parts.next()?.into(),
                state: parts.next()?.into(),
            })
        })
        .collect())
}

fn run(session: &Session, args: &[&str]) -> io::Result<String> {
    if session.stopped() {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "session stopped",
        ));
    }
    let mut child = Command::new("adb")
        .creation_flags(0x08000000)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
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
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn ensure_ports(mut run: impl FnMut(&[&str]) -> io::Result<String>) -> io::Result<()> {
    // Check actual mappings so even a replug between polls is detected.
    let list = run(&["--list"])?;
    for port in ["tcp:7000", "tcp:7001"] {
        if !list
            .lines()
            .any(|line| line.split_whitespace().rev().take(2).eq([port, port]))
        {
            run(&[port, port])?;
        }
    }
    Ok(())
}

pub fn watch(session: Session) {
    let mut previous = None;
    while !session.stopped() {
        let result = ensure_ports(|args| {
            let mut command = vec!["-d", "reverse"];
            command.extend_from_slice(args);
            let output = run(&session, &command)?;
            if args.len() == 2 {
                session.log(format!("ADB reverse restored: {}", args[0]));
            }
            Ok(output)
        });
        if session.stopped() {
            break;
        }
        let status = match &result {
            Ok(()) => Status::WaitingForViewer,
            Err(e)
                if e.kind() == io::ErrorKind::NotFound
                    || e.to_string().contains("more than one") =>
            {
                Status::SetupRequired
            }
            Err(e) if e.to_string().contains("unauthorized") => Status::Authorizing,
            Err(_) => Status::WaitingForUsb,
        };
        if previous != Some(status) {
            session.usb(status);
            match result {
                Ok(()) => session.log("USB video and touch ready"),
                Err(e) => session.log(format!("Waiting for USB tablet: {e}")),
            }
            previous = Some(status);
        }
        session.wait(Duration::from_secs(2));
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repairs_only_missing_or_incorrect_ports() {
        for (list, expected) in [
            ("", vec!["tcp:7000", "tcp:7001"]),
            (
                "Usb tcp:7000 tcp:7000\r\nUsb tcp:7001 tcp:7002",
                vec!["tcp:7001"],
            ),
            ("Usb tcp:7000 tcp:7000\nUsb tcp:7001 tcp:7001\n", vec![]),
        ] {
            let mut calls = Vec::new();
            ensure_ports(|args| {
                if args == ["--list"] {
                    return Ok(list.into());
                }
                assert_eq!(args[0], args[1]);
                calls.push(args[0].to_owned());
                Ok(String::new())
            })
            .unwrap();
            assert_eq!(calls, expected);
        }
    }
}
