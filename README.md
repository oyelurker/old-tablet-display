# old-tablet-display

Stream a Windows desktop output over USB to a fullscreen Android tablet. To use the tablet as a 16:10 extended desktop, capture a second output from the separately installed Virtual Display Driver. With one active output the tablet mirrors that desktop. A second USB connection sends primary-finger taps and drags as Windows left mouse input.

## Windows release candidate

[Illustrated quick start](packaging/windows/QUICKSTART.md) · [Release notes](packaging/windows/RELEASE.md) · [Build and verification](packaging/windows/README.md) · [Security reporting](SECURITY.md)

Version 1.0.0-rc.1 is a local test candidate. The Windows files are unsigned. The Android viewer uses the existing release certificate. Public distribution awaits the [remaining checks](docs/roadmap.md#4h).

![Desktop settings](docs/guide/settings.png)

## Build

Use Windows x64 with stable MSVC Rust, Visual Studio C++ build tools and a Windows SDK. For Android development use SDK Platform 36, Build Tools 35.0.0 and JDK 17. The CLI also needs Android Platform Tools on PATH. Set ANDROID_HOME and JAVA_HOME in the Android build shell only.

From the repository root in PowerShell run

```powershell
cargo build --locked --manifest-path host/Cargo.toml
cargo test --locked --manifest-path host/Cargo.toml
cargo build --release --locked --manifest-path host/Cargo.toml
.\android\gradlew.bat -p android assembleDebug
```

## Windows desktop preview

The Phase 4G preview uses app-local ADB and the signed 0.2.0 viewer. Install both halves together. Earlier hosts and viewers cannot pair. The debug APK above installs as **Display Debug** and is separate from the release app.

For staging, use the [verified signed APK](android/RELEASE.md) from the release build, or pass `--viewer PATH_TO_SIGNED_APK` to the staging script with an exact copy matching [viewer.lock.json](desktop/viewer.lock.json). No key is needed to stage an existing signed APK. Run these commands from the repository root with Python 3.10+, a Windows tar.exe with Zstandard support and the Windows SDK resource compiler installed. The first staging run downloads [pinned MSYS2 components](desktop/ADB-NOTICE.md) and checks their SHA-256 hashes. Re-run staging after changing the APK or cleaning the target directory.

```powershell
cargo test --locked --manifest-path desktop/Cargo.toml
cargo build --release --locked --manifest-path desktop/Cargo.toml
python desktop/stage.py
.\desktop\target\release\tablet-display-desktop.exe
```

Keep the generated tools folder beside the executable. A staged app needs no Python, Gradle or ADB on PATH. Use `python desktop/stage.py --profile debug` for debug builds.

1. Stop the CLI first. Both hosts use loopback ports 7000 and 7001. Connect an unlocked tablet. Expand **USB setup and driver help** to enable debugging and authorize the PC. Choose a tablet if several are connected. Stop the session before switching tablets.
2. Choose **Install Viewer** or **Update Viewer**, confirm the tablet and approve any Android prompt. Then choose **Open Viewer**. Version 0.2.0 or newer offers Open directly. If you still have a pre-4F debug build of **Old Tablet Display**, follow the [one-time migration](android/RELEASE.md#one-time-migration). The desktop app never uninstalls the viewer.
3. Choose **Mirror** for the primary or another active screen. **Identify** shows the numbers. Choose **Extend** for an independent desktop. Connect and authorize the tablet before starting Extend.
4. Choose a quality profile and click **Start Display**. High uses native dimensions. Balanced and Battery saver cap the longer edge at 1440 and 1280 pixels. Custom sets both dimensions explicitly. Measured rates can fall to zero when nothing changes.
5. Compare all eight digits on the PC and tablet within one minute. Select **Codes match** on both devices only if they agree and you initiated the connection. Otherwise choose **Reject** and stop the display. The tablet can reconnect automatically while both processes retain the session. Restart Display to switch tablets or recover after the viewer process is killed.
6. **Stop Display** ends the session. Turning off touch also releases an active drag. Closing the window can keep the session in the notification area. Click the tray icon or run the executable again to reopen. Right-click the icon for Open, Start Display, Stop Display, Restore Displays and Exit.

If Extend reports a missing driver, choose **Install Virtual Display Driver** and confirm to download the [official x64 Virtual Driver Control 2.0.1 installer](https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/tag/26.12.3). The app checks the pinned SHA-256 and SignPath Foundation signature before opening setup. In Virtual Driver Control choose **Dashboard > Display driver lifecycle > Download & install** and approve the Windows prompt. Refresh after installation. **Use Mirror Mode Instead** skips setup.

Before changing displays the host saves `%LOCALAPPDATA%\old-tablet-display\pending-layout.bin`. Stop or Exit restores the saved paths and modes. Hiding in the tray keeps streaming. If you rearrange screens manually, the host keeps your changes and offers **Restore Previous Display Layout**. After a forced kill, relaunch and use that banner or choose **Restore Displays** from the tray while idle. Reconnect the same monitors first. If Windows cannot validate the layout or the physical primary has changed, recovery keeps the file and blocks new Extend sessions. Mirror remains available.

Settings and two rotating log files live under `%LOCALAPPDATA%\OldTabletDisplay`. **Diagnostics** can copy recent session activity. Launch preferences apply when you open the app. They do not register a Windows sign-in task. The [paired USB protocol](docs/protocol.md) is for trusted local testing. Pairing does not limit the permissions you grant to a computer through USB debugging.

## Set up a 1920×1200 virtual display on Windows

1. These manual steps are optional. Extend checks the signed MttVDD package and its adapter path, so other adapters such as Splashtop's LuminonCore IDDCX can stay connected.
2. Download the signed `VirtualDriverControl-*-x64.exe` from the [Virtual Display Driver releases](https://github.com/VirtualDrivers/Virtual-Display-Driver/releases) and run it from outside this repository. In **Dashboard → Display driver lifecycle**, choose **Download & install** and approve the Windows administrator prompt.
3. Once Control reports **Driver online**, set the virtual display count to **1**. If Windows does not offer **1920 × 1200**, add **1920 × 1200** at **60 Hz** in Control's **Display Modes** panel and apply it.
4. Open **Settings → System → Display**. Use **Identify**, select the new virtual screen, and choose **Extend desktop to this display**. Set **Display resolution** to **1920 × 1200** and **Display orientation** to **Landscape**, then keep the changes. This is the landscape equivalent of the tablet's 1200 × 1920 panel.
5. Run the USB smoke test below with `--extend` or select an active output manually with `--monitor N`. Move a window onto that display and check that it appears on the tablet.

If you cannot add the mode in Control, back up `C:\VirtualDisplayDriver\vdd_settings.xml` and open it as an administrator. Add the following entry inside `<resolutions>`, then use **Restart device** in Control and select the new resolution in Windows.

```xml
<resolution>
    <width>1920</width>
    <height>1200</height>
    <refresh_rate>60</refresh_rate>
</resolution>
```

## USB smoke test

Enable USB debugging, connect a single Android 5.0+ tablet with a data cable, and authorize the computer. Check that the tablet appears as `device`.

```powershell
adb devices
adb install -r android/app/build/outputs/apk/debug/app-debug.apk
.\host\target\release\old-tablet-display.exe
```

In a second terminal run

```powershell
adb reverse --list
adb shell am start -n org.oldtabletdisplay.viewer.debug/org.oldtabletdisplay.viewer.MainActivity
```

Compare the eight digits in the host terminal with the tablet. If they agree, tap **Codes match** and enter the eight digits in the host terminal. Type `reject` to deny a request or `stop` to end the session.

Move a window on the selected display. Confirm the image follows, fills the available area with preserved aspect ratio, and resumes after leaving and reopening the app. The host logs the display and encoder. Use `adb logcat -s TabletDisplay` to inspect viewer errors.

The host lists active DXGI outputs with the primary first, then other outputs by numeric device suffix. Mirror defaults to the primary. `--monitor N` first checks the one-based list index, then the Windows device suffix. For a list of `[1] DISPLAY1` and `[2] DISPLAY38`, both `--monitor 2` and `--monitor 38` select the extended screen. Use `--software` to exercise OpenH264.

Check that both reverse mappings appear. Tap targets near each corner of the video, drag a window by its title bar, and release. Check that touches in any letterbox margins have no effect and that a second finger does not take over a drag.

By default the host checks `adb -d reverse --list` every two seconds and repairs missing or incorrect mappings on the single USB device. Unplug the cable with the viewer open. The tablet should return to the connection screen until video resumes. Reconnect, check both mappings again and repeat the drag test without restarting either app.

For manual setup run `adb reverse tcp:7000 tcp:7000` and `adb reverse tcp:7001 tcp:7001` before starting the host with `--skip-adb`. This disables the watcher, so restore both mappings manually after each replug. Ctrl+C stops the host. To remove mappings afterwards, run `adb reverse --remove tcp:7000` and `adb reverse --remove tcp:7001`.

## Optional display switching

`--mirror` is the default. `--extend` (legacy alias `--auto-display`) selects a single verified virtual target automatically. It uses the selected USB device's physical dimensions in landscape and prefers the closest same-aspect mode if native is unavailable. `--skip-adb` skips sizing. Video quality settings apply separately. Ctrl+C restores the pre-session layout. USB replug keeps the session active.

### Phase 4E hardware verification

Record the primary, positions, scaling, resolutions and active outputs in Windows Display Settings. Start with the VDD disconnected in Display Settings but enabled in Device Manager. Save work before testing a forced kill.

1. **Mirror**. Start with the primary and then choose another active screen. Confirm video and touch follow the selection. Verify no layout change or new pending file.
2. **Driver onboarding**. On a PC without MttVDD, leave Splashtop installed. Select Extend, cancel installation, and use **Use Mirror Mode Instead**. Repeat and confirm the signed setup flow. A disabled VDD should show enable instructions.
3. **Extend**. With a connected, authorized tablet and High quality, check the logged output against the VDD. Confirm 1920x1200 on the SM-T515, check touch at all four corners and move a browser window onto it. Verify the pending file exists and physical displays retain their positions and scaling. Repeat with Splashtop and a second physical display active.
4. **Stop and Exit**. Test Stop, tray Exit and closing with tray hiding disabled. Compare the layout with the recorded baseline, check the browser is reachable and verify the pending file disappears. Repeat with the VDD already active at a different resolution. Manually rearrange a screen during a session and check that Stop offers recovery instead of overriding the edit.
5. **Forced termination**. While the pending file exists, end the desktop process in Task Manager, relaunch and click **Restore Previous Display Layout**. Repeat using **Restore Displays** in the idle tray. Check the primary, full baseline layout, pending file removal and absence of a banner on the following launch.

## Video path

The Windows host defaults to the monitor's native resolution at up to 30 fps and a target of 10 Mbps. To try a smaller stream, run

```powershell
.\host\target\release\old-tablet-display.exe --width 1440 --height 900 --bitrate 10 --fps 30
```

Set just one dimension to preserve the monitor's aspect ratio. Setting both stretches the image to the requested size. Dimensions round down to even pixels. Bitrate is in whole Mbps.

The host composites the DXGI hardware pointer onto the BGRA image before rotation, scaling and I420 conversion. Pointer moves trigger updates even on a static desktop. Media Foundation takes NV12 and OpenH264 provides software fallback. Use a release build for latency measurements.

The viewer feeds complete access units to MediaCodec and drains output directly to a SurfaceView. Android 11+ devices with decoder low-latency support enable it. Actual latency depends on capture, encoding, USB transport and the device decoder.

See [protocol.md](docs/protocol.md) for the packet layout.
