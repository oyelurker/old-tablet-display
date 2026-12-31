use super::*;

fn path(id: u32, tech: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> Path {
    let mut p = Path::default();
    p.sourceInfo.id = id;
    p.targetInfo.id = id;
    p.targetInfo.outputTechnology = tech;
    p.targetInfo.targetAvailable = true.into();
    p
}

fn physical() -> Layout {
    let mut paths = vec![];
    let mut modes = vec![];
    for (id, x, y) in [(0, 0, 0), (1, 1920, -300), (2, -1920, 100)] {
        let mut p = path(id, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI);
        p.flags = 1;
        p.sourceInfo.Anonymous.modeInfoIdx = id;
        p.targetInfo.scaling = DISPLAYCONFIG_SCALING_IDENTITY;
        paths.push(p);
        modes.push(Mode {
            infoType: DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE,
            id,
            Anonymous: DISPLAYCONFIG_MODE_INFO_0 {
                sourceMode: DISPLAYCONFIG_SOURCE_MODE {
                    width: 1920,
                    height: 1080,
                    position: windows::Win32::Foundation::POINTL { x, y },
                    ..Default::default()
                },
            },
            ..Default::default()
        });
    }
    Layout {
        paths,
        modes,
        raw: vec![],
    }
}

#[test]
fn activation_and_resize_preserve_three_displays() -> Result<()> {
    let before = physical();
    let vdd = path(3, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_WIRED);
    let active = before.plan(vdd, (1280, 800))?;
    let resized = active.plan(vdd, (1920, 1200))?;
    assert_eq!(before.primary()?, resized.primary()?);
    assert!(resized.preserves(&before, None));
    assert!(!active.same(&resized));
    let mode = resized.mode(resized.find(target(&vdd)).unwrap())?;
    assert_eq!(
        (mode.width, mode.height, mode.position.x, mode.position.y),
        (1920, 1200, 3840, -300)
    );
    let mut moved = resized.clone();
    unsafe {
        moved.modes[1].Anonymous.sourceMode.position.x += 50;
    }
    assert!(!moved.preserves(&before, None));
    assert!(!moved.same(&resized));
    Ok(())
}

#[test]
fn reject_bad_source_or_virtual_primary() {
    let mut original = physical();
    original.paths[0].targetInfo.outputTechnology =
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL;
    assert!(original.primary().is_err());
    let mut original = physical();
    original.paths[1].sourceInfo.Anonymous.modeInfoIdx = u32::MAX;
    assert!(original.primary().is_err());
}

#[test]
fn refuse_to_reuse_physical_source() {
    let original = physical();
    let mut vdd = path(3, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_WIRED);
    vdd.sourceInfo.id = 1;
    assert!(original.plan(vdd, (1280, 800)).is_err());
}

#[test]
fn monitor_identity_on_shared_gpu_is_exact() {
    let child = r"DISPLAY\MTT1337\1&28A6823A&0&UID256";
    assert!(matches_device(
        r"\\?\DISPLAY#MTT1337#1&28a6823a&0&UID256#{monitor}",
        child
    ));
    assert!(!matches_device(
        r"\\?\DISPLAY#MTT1337#1&28a6823a&0&UID2560#{monitor}",
        child
    ));
    assert!(!matches_device(
        r"\\?\DISPLAY#CMN1521#5&2e0e194d&0&UID512#{monitor}",
        child
    ));
}

#[test]
fn recognize_virtual_target_sharing_the_laptop_source() {
    let mut layout = physical();
    let mut virtual_path = path(8, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_WIRED);
    let key = target(&virtual_path);
    layout.paths.push(virtual_path);
    assert!(!layout.cloned(key));
    virtual_path.sourceInfo = layout.paths[0].sourceInfo;
    *layout.paths.last_mut().unwrap() = virtual_path;
    assert!(layout.cloned(key));
}
