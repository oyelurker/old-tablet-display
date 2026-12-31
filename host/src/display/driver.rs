use crate::Result;
use std::{os::windows::process::CommandExt, process::Command};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Driver {
    Absent,
    Disabled,
    Fault,
    Unverified,
    Ambiguous,
    Enabled(String),
}

fn powershell(script: &str) -> Result<String> {
    let root = std::env::var_os("SystemRoot").ok_or("Missing Windows directory")?;
    // Avoid inheriting incompatible PowerShell Core modules from the CLI.
    let home = std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0");
    let output = Command::new(home.join("powershell.exe"))
        .env("PSModulePath", home.join("Modules"))
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()?;
    if !output.status.success() {
        #[cfg(test)]
        eprintln!(
            "{} {:?}",
            String::from_utf8_lossy(&output.stderr),
            output.status
        );
        return Err("Windows display driver operation failed or was cancelled".into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

pub fn driver() -> Result<Driver> {
    let response = powershell(include_str!("driver.ps1"))?;
    Ok(match response.as_str() {
        "absent" => Driver::Absent,
        "disabled" => Driver::Disabled,
        "fault" => Driver::Fault,
        "unverified" => Driver::Unverified,
        "ambiguous" => Driver::Ambiguous,
        other => Driver::Enabled(
            other
                .strip_prefix("ready ")
                .filter(|s| !s.is_empty())
                .ok_or("Cannot identify Windows display adapter")?
                .to_owned(),
        ),
    })
}

/// Windows can expose an indirect monitor's CCD target on the rendering GPU.
/// Its PnP parent still identifies the adapter which created the monitor.
pub(super) fn monitor_ids(adapter: &str) -> Result<Vec<String>> {
    let monitors = powershell(
        r#"
        $ErrorActionPreference = 'Stop'
        foreach ($m in (Get-PnpDevice -Class Monitor -PresentOnly)) {
            $parent = Get-PnpDeviceProperty -InstanceId $m.InstanceId -KeyName DEVPKEY_Device_Parent
            "$($parent.Data)|$($m.InstanceId)"
        }
    "#,
    )?;
    Ok(monitors
        .lines()
        .filter_map(|line| line.split_once('|'))
        .filter(|(parent, child)| parent.eq_ignore_ascii_case(adapter) && !child.is_empty())
        .map(|(_, child)| child.to_owned())
        .collect())
}

/// Invoke only after explicit user consent. The official UI handles elevation.
pub fn install_driver() -> Result<()> {
    if driver()? != Driver::Absent {
        return Err("Display driver state changed. Refresh before installing.".into());
    }
    powershell(include_str!("install.ps1"))?;
    Ok(())
}
