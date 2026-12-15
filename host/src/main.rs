use old_tablet_display::{Config, DisplayMode, Engine, EventKind, Result};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use windows::Win32::System::Console::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_options() -> Result<()> {
        let parse = |args: &str| parse(args.split_whitespace().map(String::from));
        let defaults = parse("")?;
        assert!(defaults.display_mode == DisplayMode::Mirror && !defaults.skip_adb);
        let manual = parse("--auto-display --skip-adb")?;
        assert!(manual.display_mode == DisplayMode::Extend && manual.skip_adb);
        assert_eq!((defaults.width, defaults.height), (None, None));
        assert_eq!((defaults.rate.bps, defaults.rate.fps), (10_000_000, 30));
        let custom = parse("--width 1440 --height 900 --bitrate 8 --fps 60")?;
        assert_eq!((custom.width, custom.height), (Some(1440), Some(900)));
        assert_eq!((custom.rate.bps, custom.rate.fps), (8_000_000, 60));
        for invalid in ["--fps 0", "--width -1", "--height", "--bitrate 99999"] {
            assert!(parse(invalid).is_err());
        }
        Ok(())
    }
}
fn parse(mut args: impl Iterator<Item = String>) -> Result<Config> {
    let mut options = Config::default();
    while let Some(arg) = args.next() {
        let mut number = |max: u32| -> Result<u32> {
            args.next()
                .and_then(|s| s.parse().ok())
                .filter(|v| (1..=max).contains(v))
                .ok_or_else(|| format!("{arg} requires an integer from 1 to {max}").into())
        };
        match arg.as_str() {
                "--skip-adb" => options.skip_adb = true,
                "--auto-display" | "--extend" => options.display_mode = DisplayMode::Extend,
                "--mirror" => options.display_mode = DisplayMode::Mirror,
                "--software" => options.software = true,
                "--monitor" => options.monitor = Some(number(u32::MAX)?),
                "--width" => options.width = Some(number(16384)? as usize),
                "--height" => options.height = Some(number(16384)? as usize),
                "--bitrate" => options.rate.bps = number(i32::MAX as u32 / 1_000_000)? * 1_000_000,
                "--fps" => options.rate.fps = number(240)?,
                _ => return Err("Usage: old-tablet-display [--monitor N] [--skip-adb] [--mirror | --extend] [--software] [--width px] [--height px] [--bitrate mbps] [--fps n]".into()),
            }
    }
    Ok(options)
}

static STOP: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn on_control(event: u32) -> windows::core::BOOL {
    let handled = matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT);
    if handled {
        STOP.store(true, Ordering::Relaxed);
    }
    handled.into()
}

fn main() -> Result<()> {
    let mut options = parse(std::env::args().skip(1))?;
    if std::env::current_exe()?
        .with_file_name("tools")
        .join("adb/adb.exe")
        .is_file()
    {
        options.adb = old_tablet_display::Adb::bundled()?;
    }
    unsafe { SetConsoleCtrlHandler(Some(on_control), true) }?;
    let mut engine = Engine::default();
    let events = engine.subscribe();
    engine.start(options)?;
    let (input, lines) = std::sync::mpsc::sync_channel(4);
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(std::result::Result::ok) {
            if input.send(line).is_err() {
                break;
            }
        }
    });
    let mut shown = None;
    while !STOP.load(Ordering::Relaxed) && engine.running() {
        let request = engine.pairing();
        if request != shown {
            if let Some(p) = request {
                eprintln!(
                    "Pair tablet {:08} - compare both screens. Confirm on tablet and enter the matching code here, or type reject.",
                    p.code
                );
            }
            shown = request;
        }
        if let Ok(line) = lines.try_recv() {
            if line.trim() == "stop" {
                break;
            }
            if let Some(p) = request {
                engine.answer_pairing(p, line.trim() == format!("{:08}", p.code));
            }
        }
        if let Ok(event) = events.recv_timeout(Duration::from_millis(50)) {
            if let EventKind::Log(message) = event.kind {
                eprintln!("{message}");
            }
        }
    }
    let result = engine.stop();
    for event in events.try_iter() {
        if let EventKind::Log(message) = event.kind {
            eprintln!("{message}");
        }
    }
    result
}
