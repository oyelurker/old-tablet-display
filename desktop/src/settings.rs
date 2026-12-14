use old_tablet_display::{Config, DisplayMode, Rate};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    High,
    Balanced,
    BatterySaver,
    Custom,
}

impl Quality {
    pub fn name(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Balanced => "Balanced",
            Self::BatterySaver => "Battery saver",
            Self::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub display: Option<u32>,
    pub auto_display: bool,
    pub touch: bool,
    pub hardware: bool,
    pub quality: Quality,
    pub width: usize,
    pub height: usize,
    pub mbps: u32,
    pub fps: u32,
    pub light: bool,
    pub start_hidden: bool,
    pub start_stream: bool,
    pub close_to_tray: bool,
    pub explained_tray: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            display: None,
            auto_display: false,
            touch: true,
            hardware: true,
            quality: Quality::High,
            width: 1920,
            height: 1200,
            mbps: 10,
            fps: 30,
            light: false,
            start_hidden: false,
            start_stream: false,
            close_to_tray: true,
            explained_tray: false,
        }
    }
}

pub fn directory() -> io::Result<PathBuf> {
    let path = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| io::Error::other("LOCALAPPDATA is missing"))?;
    Ok(PathBuf::from(path).join("OldTabletDisplay"))
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw = match fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let value: Self = toml::from_str(&raw).map_err(|_| "Invalid settings file".to_owned())?;
        value.config()?;
        Ok(value)
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.config()?;
        let data = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("tmp");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&tmp, data)
            .and_then(|_| fs::rename(&tmp, path))
            .map_err(|e| e.to_string())
    }
    pub fn config(&self) -> Result<Config, String> {
        if self.version != 1 {
            return Err("Unsupported settings version".into());
        }
        if !(2..=4096).contains(&self.width)
            || !(2..=4096).contains(&self.height)
            || self.width % 2 != 0
            || self.height % 2 != 0
            || !(1..=100).contains(&self.mbps)
            || !(1..=120).contains(&self.fps)
        {
            return Err("Use even dimensions from 2 to 4096, 1–100 Mbps and 1–120 fps.".into());
        }
        let (edge, mbps, fps) = match self.quality {
            Quality::High => (None, 10, 30),
            Quality::Balanced => (Some(1440), 8, 30),
            Quality::BatterySaver => (Some(1280), 5, 24),
            Quality::Custom => (None, self.mbps, self.fps),
        };
        let custom = self.quality == Quality::Custom;
        let config = Config {
            display_number: if self.auto_display {
                None
            } else {
                self.display
            },
            display_mode: if self.auto_display {
                DisplayMode::Extend
            } else {
                DisplayMode::Mirror
            },
            touch_enabled: self.touch,
            software: !self.hardware,
            max_long_edge: edge,
            width: custom.then_some(self.width),
            height: custom.then_some(self.height),
            rate: Rate {
                bps: mbps * 1_000_000,
                fps,
            },
            ..Config::default()
        };
        config.validate().map_err(|e| e.to_string())?;
        Ok(config)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiles_and_limits() {
        for (quality, edge, mbps, fps) in [
            (Quality::High, None, 10, 30),
            (Quality::Balanced, Some(1440), 8, 30),
            (Quality::BatterySaver, Some(1280), 5, 24),
            (Quality::Custom, None, 12, 60),
        ] {
            let c = Settings {
                quality,
                mbps: 12,
                fps: 60,
                ..Default::default()
            }
            .config()
            .unwrap();
            assert_eq!(
                (c.max_long_edge, c.rate.bps, c.rate.fps),
                (edge, mbps * 1_000_000, fps)
            );
            assert_eq!(c.width, (quality == Quality::Custom).then_some(1920));
            assert_eq!(c.display_mode, DisplayMode::Mirror);
        }
        assert!(
            Settings {
                width: 319,
                ..Default::default()
            }
            .config()
            .is_err()
        );
    }
    #[test]
    fn extend_ignores_saved_mirror_screen() {
        let mut s = Settings {
            display: Some(38),
            auto_display: true,
            ..Default::default()
        };
        let c = s.config().unwrap();
        assert_eq!(c.display_mode, DisplayMode::Extend);
        assert_eq!(c.display_number, None);
        s.auto_display = false;
        assert_eq!(s.config().unwrap().display_number, Some(38));
    }
    #[test]
    fn settings_round_trip_and_reject_future_versions() {
        let dir = std::env::temp_dir().join(format!("otd-settings-{}", std::process::id()));
        let path = dir.join("test.toml");
        let mut s = Settings {
            display: Some(21),
            touch: false,
            ..Default::default()
        };
        s.save(&path).unwrap();
        s.light = true;
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
        fs::write(&path, "version=2").unwrap();
        assert!(Settings::load(&path).is_err());
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
