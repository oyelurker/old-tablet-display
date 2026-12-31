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

mod driver;
mod snapshot;
#[cfg(test)]
mod tests;
use crate::{Result, Session};
pub use driver::{Driver, driver, install_driver};
pub use snapshot::pending;
use snapshot::query;
use std::time::Duration;
use windows::Win32::{Foundation::LUID, Graphics::Gdi::*};

type Path = DISPLAYCONFIG_PATH_INFO;
type Mode = DISPLAYCONFIG_MODE_INFO;
type Key = (LUID, u32);
fn target(p: &Path) -> Key {
    (p.targetInfo.adapterId, p.targetInfo.id)
}
fn source(p: &Path) -> Key {
    (p.sourceInfo.adapterId, p.sourceInfo.id)
}

fn check(code: i32) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(code).into())
    }
}
fn header<T>(
    kind: DISPLAYCONFIG_DEVICE_INFO_TYPE,
    (adapter, id): Key,
) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: kind,
        size: size_of::<T>() as u32,
        adapterId: adapter,
        id,
    }
}
fn adapter(id: LUID) -> Result<String> {
    let mut info = DISPLAYCONFIG_ADAPTER_NAME {
        header: header::<DISPLAYCONFIG_ADAPTER_NAME>(
            DISPLAYCONFIG_DEVICE_INFO_GET_ADAPTER_NAME,
            (id, 0),
        ),
        ..Default::default()
    };
    check(unsafe { DisplayConfigGetDeviceInfo(&mut info.header) })?;
    Ok(String::from_utf16_lossy(&info.adapterDevicePath)
        .trim_end_matches('\0')
        .to_owned())
}
fn matches_device(path: &str, id: &str) -> bool {
    let prefix = format!(r"\\?\{}#", id.replace('\\', "#"));
    path.get(..prefix.len())
        .is_some_and(|s| s.eq_ignore_ascii_case(&prefix))
}
fn monitor_path(p: &Path) -> Result<String> {
    let mut info = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: header::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(
            DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            target(p),
        ),
        ..Default::default()
    };
    check(unsafe { DisplayConfigGetDeviceInfo(&mut info.header) })?;
    Ok(String::from_utf16_lossy(&info.monitorDevicePath)
        .trim_end_matches('\0')
        .to_owned())
}
fn gdi(p: &Path) -> Result<DISPLAYCONFIG_SOURCE_DEVICE_NAME> {
    let mut info = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
        header: header::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(
            DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            source(p),
        ),
        ..Default::default()
    };
    check(unsafe { DisplayConfigGetDeviceInfo(&mut info.header) })?;
    Ok(info)
}
fn number(p: &Path) -> Result<u32> {
    Ok(String::from_utf16_lossy(&gdi(p)?.viewGdiDeviceName)
        .trim_end_matches('\0')
        .strip_prefix(r"\\.\DISPLAY")
        .ok_or("Unknown display name")?
        .parse()?)
}
#[derive(Clone)]
struct Layout {
    paths: Vec<Path>,
    modes: Vec<Mode>,
    raw: Vec<u8>,
}
impl Layout {
    fn active() -> Result<Self> {
        query(QDC_ONLY_ACTIVE_PATHS)
    }
    fn mode(&self, p: &Path) -> Result<DISPLAYCONFIG_SOURCE_MODE> {
        let i = unsafe { p.sourceInfo.Anonymous.modeInfoIdx };
        let m = self
            .modes
            .get(i as usize)
            .filter(|m| {
                m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE
                    && (m.adapterId, m.id) == source(p)
            })
            .ok_or("Invalid display source")?;
        Ok(unsafe { m.Anonymous.sourceMode })
    }
    fn signal(&self, path: &Path) -> Option<DISPLAYCONFIG_VIDEO_SIGNAL_INFO> {
        let index = unsafe { path.targetInfo.Anonymous.modeInfoIdx };
        let m = self.modes.get(index as usize)?;
        if m.infoType != DISPLAYCONFIG_MODE_INFO_TYPE_TARGET || (m.adapterId, m.id) != target(path)
        {
            return None;
        }
        Some(unsafe { m.Anonymous.targetMode.targetVideoSignalInfo })
    }
    fn primary(&self) -> Result<Key> {
        let mut primary = None;
        for p in &self.paths {
            let mode = self.mode(p)?;
            if p.flags & 1 == 0 {
                return Err("Inactive recovery path".into());
            }
            if mode.position.x == 0
                && mode.position.y == 0
                && matches!(p.targetInfo.outputTechnology.0, 0..=6 | 8..=14 | i32::MIN)
            {
                primary = Some(target(p));
            }
        }
        primary.ok_or_else(|| "Cannot verify a physical primary display".into())
    }
    fn find(&self, key: Key) -> Option<&Path> {
        self.paths.iter().find(|p| target(p) == key)
    }
    fn cloned(&self, key: Key) -> bool {
        self.find(key).is_some_and(|p| {
            self.paths
                .iter()
                .any(|q| target(q) != key && source(q) == source(p))
        })
    }
    fn preserves(&self, old: &Self, except: Option<Key>) -> bool {
        old.paths
            .iter()
            .filter(|p| Some(target(p)) != except)
            .all(|p| {
                self.find(target(p)).is_some_and(|q| {
                    source(p) == source(q)
                        && old.mode(p).ok() == self.mode(q).ok()
                        && same_signal(old.signal(p), self.signal(q))
                        && p.targetInfo.rotation == q.targetInfo.rotation
                        && p.targetInfo.scaling == q.targetInfo.scaling
                        && p.targetInfo.refreshRate == q.targetInfo.refreshRate
                })
            })
    }
    fn same(&self, other: &Self) -> bool {
        self.paths
            .iter()
            .map(target)
            .eq(other.paths.iter().map(target))
            && self.preserves(other, None)
    }
    fn submit(&self, action: SET_DISPLAY_CONFIG_FLAGS) -> Result<()> {
        check(unsafe {
            SetDisplayConfig(
                Some(&self.paths),
                Some(&self.modes),
                SDC_USE_SUPPLIED_DISPLAY_CONFIG | action,
            )
        })
    }
    fn apply(&self, primary: Key) -> Result<()> {
        if self.primary()? != primary || Self::active()?.primary()? != primary {
            return Err("Primary display changed. Reconnect the original screens.".into());
        }
        self.submit(SDC_VALIDATE)?;
        self.submit(SDC_APPLY)?;
        if Self::active()?.primary()? != primary {
            return Err("Primary display verification failed".into());
        }
        Ok(())
    }
    fn check_snapshot(&self) -> Result<Key> {
        let primary = self.primary()?;
        if self.paths.iter().any(|p| self.signal(p).is_none()) {
            return Err("Saved layout has an invalid target mode".into());
        }
        Ok(primary)
    }
    fn restore(&self) -> Result<()> {
        let primary = self.check_snapshot()?;
        if !Self::active()?.same(self) {
            self.apply(primary)?;
        }
        let actual = Self::active()?;
        if actual.primary()? != primary || !actual.same(self) {
            return Err("Display restore could not be verified".into());
        }
        snapshot::clear()
    }
    fn virtual_path(&self, id: &str) -> Result<Path> {
        let mut selected = None;
        let monitors = driver::monitor_ids(id)?;
        for p in &self.paths {
            if !p.targetInfo.targetAvailable.as_bool() {
                continue;
            }
            if !matches_device(&adapter(p.targetInfo.adapterId)?, id) {
                let path = monitor_path(p)?;
                if !monitors.iter().any(|child| matches_device(&path, child)) {
                    continue;
                }
            }
            if let Some(old) = selected {
                if target(&old) != target(p) {
                    return Err("Configure one Virtual Display Driver output".into());
                }
                if old.flags & 1 != 0 {
                    continue;
                }
            }
            selected = Some(*p);
        }
        selected.ok_or_else(|| "No available Virtual Display Driver target".into())
    }
}

fn same_signal(
    a: Option<DISPLAYCONFIG_VIDEO_SIGNAL_INFO>,
    b: Option<DISPLAYCONFIG_VIDEO_SIGNAL_INFO>,
) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            a.activeSize == b.activeSize
                && a.totalSize == b.totalSize
                && a.pixelRate == b.pixelRate
                && a.hSyncFreq == b.hSyncFreq
                && a.vSyncFreq == b.vSyncFreq
                && a.scanLineOrdering == b.scanLineOrdering
        }
        (None, None) => true,
        _ => false,
    }
}

pub fn restore() -> Result<()> {
    let _lock = snapshot::lock()?;
    snapshot::load()?.restore()
}

#[test]
fn exact_device_boundary() {
    assert!(matches_device(
        r"\\?\root#display#0000#{abc}",
        r"ROOT\DISPLAY\0000"
    ));
    assert!(!matches_device(
        r"\\?\root#display#00001#{abc}",
        r"ROOT\DISPLAY\0000"
    ));
    assert!(!matches_device(
        r"\\?\LCI#IDDCX#1#{abc}",
        r"ROOT\DISPLAY\0000"
    ));
}

#[test]
#[ignore = "read-only Windows CCD and signed VDD hardware check"]
fn inspect_vdd() -> Result<()> {
    let layout = Layout::active()?;
    println!("primary {:?}", layout.primary()?);
    assert!(layout.paths.iter().all(|p| layout.signal(p).is_some()));
    assert!(layout.same(&Layout::active()?));
    layout.submit(SDC_VALIDATE)?;
    let Driver::Enabled(id) = driver()? else {
        return Err("VDD unavailable".into());
    };
    let all = query(QDC_ALL_PATHS)?;
    let path = all.virtual_path(&id)?;
    println!(
        "VDD {:?}, active {}, preferred {:?}",
        number(&path),
        path.flags & 1 != 0,
        preferred(&path)
    );
    let plan = layout.plan(path, (1920, 1200))?;
    assert_eq!(plan.primary()?, layout.primary()?);
    assert!(plan.preserves(&layout, Some(target(&path))));
    plan.submit(SDC_VALIDATE)?;
    println!("Validated 1920x1200");
    if path.flags & 1 == 0 {
        layout.plan(path, preferred(&path)?)?.submit(SDC_VALIDATE)?;
    }
    Ok(())
}

type Size = (u32, u32);
fn ranked(mut modes: Vec<Size>, (w, h): Size) -> Vec<Size> {
    modes.retain(|&(x, y)| x >= y && y > 0 && x <= 16384);
    modes.sort_unstable_by_key(|&(x, y)| {
        let aspect = (x * h).abs_diff(w * y);
        (
            aspect != 0,
            u64::from(aspect) * 100000 / u64::from(y),
            x.abs_diff(w) + y.abs_diff(h),
            x,
            y,
        )
    });
    modes.dedup();
    modes
}
fn preferred(path: &Path) -> Result<Size> {
    let mut info = DISPLAYCONFIG_TARGET_PREFERRED_MODE {
        header: header::<DISPLAYCONFIG_TARGET_PREFERRED_MODE>(
            DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_PREFERRED_MODE,
            target(path),
        ),
        ..Default::default()
    };
    check(unsafe { DisplayConfigGetDeviceInfo(&mut info.header) })?;
    Ok((info.width, info.height))
}

fn resolutions(p: &Path) -> Result<Vec<Size>> {
    let name = gdi(p)?;
    let mut modes = Vec::new();
    let mut dm = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    for index in 0..4096 {
        if !unsafe {
            EnumDisplaySettingsW(
                windows::core::PCWSTR(name.viewGdiDeviceName.as_ptr()),
                ENUM_DISPLAY_SETTINGS_MODE(index),
                &mut dm,
            )
        }
        .as_bool()
        {
            break;
        }
        if dm.dmBitsPerPel == 32 {
            modes.push((dm.dmPelsWidth, dm.dmPelsHeight))
        }
    }
    Ok(modes)
}

impl Layout {
    fn plan(&self, mut path: Path, (width, height): Size) -> Result<Self> {
        let mut plan = self.clone();
        let index = if let Some(index) = self.paths.iter().position(|p| target(p) == target(&path))
        {
            path = self.paths[index];
            if self
                .paths
                .iter()
                .filter(|p| source(p) == source(&path))
                .count()
                != 1
                || self.primary()? == target(&path)
            {
                return Err("Cannot resize a cloned or primary virtual display".into());
            }
            let mut mode = self.mode(&path)?;
            mode.width = width;
            mode.height = height;
            let i = unsafe { path.sourceInfo.Anonymous.modeInfoIdx };
            plan.modes[i as usize].Anonymous.sourceMode = mode;
            index
        } else {
            if self.paths.iter().any(|p| source(p) == source(&path)) {
                return Err("Virtual display source already in use".into());
            }
            let mut right = 0;
            let mut y = 0;
            for p in &self.paths {
                let m = self.mode(p)?;
                let edge = m
                    .position
                    .x
                    .checked_add(m.width.try_into()?)
                    .ok_or("Display bounds overflow")?;
                if edge > right {
                    right = edge;
                    y = m.position.y
                }
            }
            path.flags = 1;
            path.sourceInfo.Anonymous.modeInfoIdx = plan.modes.len() as u32;
            plan.modes.push(Mode {
                infoType: DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE,
                id: path.sourceInfo.id,
                adapterId: path.sourceInfo.adapterId,
                Anonymous: DISPLAYCONFIG_MODE_INFO_0 {
                    sourceMode: DISPLAYCONFIG_SOURCE_MODE {
                        width,
                        height,
                        pixelFormat: DISPLAYCONFIG_PIXELFORMAT_32BPP,
                        position: windows::Win32::Foundation::POINTL { x: right, y },
                    },
                },
            });
            plan.paths.push(path);
            plan.paths.len() - 1
        };
        // Only the virtual target needs a new signal timing.
        let info = &mut plan.paths[index].targetInfo;
        info.Anonymous.modeInfoIdx = u32::MAX;
        info.refreshRate = Default::default();
        info.scanLineOrdering = DISPLAYCONFIG_SCANLINE_ORDERING_UNSPECIFIED;
        info.rotation = DISPLAYCONFIG_ROTATION_IDENTITY;
        info.scaling = DISPLAYCONFIG_SCALING_PREFERRED;
        Ok(plan)
    }
}

pub(crate) struct Extended {
    pub(crate) tablet_size: Option<(u32, u32)>,
    session: Session,
    _lock: std::fs::File,
    original: Layout,
    applied: Option<Layout>,
    key: Key,
    changed: bool,
}
impl Extended {
    pub(crate) fn start(session: &Session, options: &mut crate::Config) -> Result<Self> {
        let Driver::Enabled(id) = driver()? else {
            return Err("A healthy signed Virtual Display Driver is required. Try Mirror.".into());
        };
        let size = if options.skip_adb {
            None
        } else {
            Some(options.adb.landscape(session, &mut options.serial)?)
        };
        let lock = snapshot::lock()?;
        let original = Layout::active()?;
        original.check_snapshot()?;
        let available = query(QDC_ALL_PATHS)?;
        let path = available.virtual_path(&id)?;
        let key = target(&path);
        let mut guard = Self {
            tablet_size: size,
            session: session.clone(),
            _lock: lock,
            original,
            key,
            changed: false,
            applied: None,
        };
        if pending() {
            return Err("Restore Previous Display Layout before extending".into());
        }
        if guard.original.cloned(key) {
            guard.split_clone(&available)?;
        } else if guard.original.find(key).is_none() {
            // Avoid a second modeset when Windows accepts the native size.
            let native = size.map(|s| guard.original.plan(path, s)).transpose()?;
            let plan = match native {
                Some(plan) if plan.submit(SDC_VALIDATE).is_ok() => plan,
                _ => guard.original.plan(path, preferred(&path)?)?,
            };
            guard.change(plan)?;
        }
        let current = Layout::active()?;
        let active = current
            .find(key)
            .ok_or("Virtual display did not activate")?;
        let mode = current.mode(active)?;
        let existing = (mode.width, mode.height);
        if let Some(size) = size {
            let mut modes = resolutions(active)?;
            modes.push(existing);
            for candidate in ranked(modes, size) {
                if candidate == existing
                    && active.targetInfo.rotation == DISPLAYCONFIG_ROTATION_IDENTITY
                {
                    break;
                }
                let plan = current.plan(*active, candidate)?;
                if plan.submit(SDC_VALIDATE).is_ok() {
                    guard.change(plan)?;
                    break;
                }
            }
        }
        let n = guard.output()?;
        options.display_number = Some(n);
        session.log(format!("Extend selected DISPLAY{n} for tablet {size:?}"));
        Ok(guard)
    }
    fn split_clone(&mut self, available: &Layout) -> Result<()> {
        // The global Windows Extend preset is safe to request only for this
        // two-screen clone. It may otherwise rearrange unrelated monitors.
        let primary = self.original.primary()?;
        if self.original.paths.len() != 2
            || primary == self.key
            || available.paths.iter().any(|p| {
                p.targetInfo.targetAvailable.as_bool() && self.original.find(target(p)).is_none()
            })
        {
            return Err("Separate the tablet from the duplicated display in Windows Display settings, then retry Extend".into());
        }
        if self.session.stopped() || !Layout::active()?.same(&self.original) {
            return Err("Display setup interrupted".into());
        }
        snapshot::save(&self.original)?;
        self.changed = true;
        check(unsafe { SetDisplayConfig(None, None, SDC_APPLY | SDC_TOPOLOGY_EXTEND) })?;
        for _ in 0..32 {
            if self.session.wait(Duration::from_millis(125)) {
                break;
            }
            let now = Layout::active()?;
            if now.paths.len() == 2
                && now.find(self.key).is_some()
                && !now.cloned(self.key)
                && now.primary()? == primary
                && now.preserves(&self.original, Some(self.key))
                && self.output().is_ok()
            {
                self.applied = Some(now);
                return Ok(());
            }
        }
        Err(
            "Windows could not separate the virtual monitor while preserving the laptop display"
                .into(),
        )
    }
    fn change(&mut self, plan: Layout) -> Result<()> {
        let primary = self.original.primary()?;
        let old = self.applied.as_ref().unwrap_or(&self.original);
        if self.session.stopped() || !Layout::active()?.same(old) {
            return Err("Display setup interrupted".into());
        }
        plan.submit(SDC_VALIDATE)?;
        if !self.changed {
            snapshot::save(&self.original)?;
            self.changed = true;
        }
        self.applied = None;
        plan.apply(primary)?;
        let mut last = None;
        for _ in 0..32 {
            if self.session.wait(Duration::from_millis(125)) {
                break;
            }
            let current = Layout::active()?;
            if !current.preserves(&self.original, Some(self.key))
                || current.paths.len() != plan.paths.len()
            {
                return Err("Windows changed another display".into());
            }
            if let Some(p) = current.find(self.key) {
                let m = current.mode(p)?;
                let wanted = plan.mode(plan.find(self.key).unwrap())?;
                if m.width == wanted.width
                    && m.height == wanted.height
                    && let Ok(n) = number(p)
                    && crate::displays().is_ok_and(|list| {
                        list.iter().any(|d| {
                            d.number == n
                                && d.bounds.right - d.bounds.left == m.width as i32
                                && d.bounds.bottom - d.bounds.top == m.height as i32
                        })
                    })
                {
                    if last == Some(n) {
                        self.applied = Some(current);
                        return Ok(());
                    }
                    last = Some(n);
                    continue;
                }
            }
            last = None;
        }
        Err("Virtual display did not stabilize".into())
    }
    pub(crate) fn output(&self) -> Result<u32> {
        let current = Layout::active()?;
        let p = current
            .find(self.key)
            .ok_or("Virtual display disconnected")?;
        if current
            .paths
            .iter()
            .filter(|q| source(q) == source(p))
            .count()
            != 1
        {
            return Err("Virtual display is cloned".into());
        }
        number(p)
    }
}
impl Drop for Extended {
    fn drop(&mut self) {
        if !self.changed {
            return;
        }
        if let Some(expected) = &self.applied
            && let Ok(now) = Layout::active()
            && !now.same(expected)
            && !now.same(&self.original)
        {
            self.session.failure(
                "Displays changed manually. Use Restore Displays to recover the saved layout."
                    .into(),
            );
            return;
        }
        if let Err(e) = self.original.restore() {
            self.session.failure(format!(
                "Display restore failed: {e}. Use Restore Displays."
            ))
        }
    }
}

#[test]
fn resolution_priority() {
    assert_eq!(
        ranked(
            vec![
                (1920, 1080),
                (1280, 800),
                (1200, 1920),
                (1920, 1200),
                (1280, 800)
            ],
            (1920, 1200)
        ),
        [(1920, 1200), (1280, 800), (1920, 1080)]
    );
}
