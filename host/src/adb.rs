use std::{io, process::Command, thread, time::Duration};

fn reverse(args: &[&str]) -> io::Result<String> {
    let output = Command::new("adb")
        .args(["-d", "reverse"])
        .args(args)
        .output()?;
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
            eprintln!("ADB reverse restored: {port}");
        }
    }
    Ok(())
}

pub fn watch() -> io::Result<()> {
    thread::Builder::new()
        .name("adb watcher".into())
        .spawn(|| {
            let mut waiting = false;
            while !crate::display::stopping() {
                match ensure_ports(reverse) {
                    Ok(()) => {
                        if waiting {
                            eprintln!("USB video and touch ready");
                        }
                        waiting = false;
                    }
                    Err(e) => {
                        if !waiting {
                            eprintln!("Waiting for USB tablet: {e}");
                        }
                        waiting = true;
                    }
                }
                thread::sleep(Duration::from_secs(2));
            }
        })?;
    Ok(())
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
