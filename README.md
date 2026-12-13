# old-tablet-display

Stream a Windows desktop output over USB to a fullscreen Android tablet. To use the tablet as a 16:10 extended desktop, capture a second output from the separately installed Virtual Display Driver. With one active output the tablet mirrors that desktop. A second USB connection sends primary-finger taps and drags as Windows left mouse input.

## Build

Use Windows x64 with stable MSVC Rust, Visual Studio C++ build tools and a Windows SDK. Install Android SDK Platform 36, Build Tools 35.0.0 and JDK 17 or 21. The CLI also needs Android Platform Tools on PATH. Set ANDROID_HOME and JAVA_HOME in the build shell.

From the repository root in PowerShell run

```powershell
cargo build --locked --manifest-path host/Cargo.toml
cargo test --locked --manifest-path host/Cargo.toml
cargo build --release --locked --manifest-path host/Cargo.toml
.\android\gradlew.bat -p android assembleDebug
```

## Windows desktop preview

The Phase 4D preview uses an app-local ADB client and development viewer. After building the Android APK above, run these commands from the repository root with Python 3.10+, a Windows tar.exe with Zstandard support and the Windows SDK resource compiler installed. The first staging run downloads [pinned MSYS2 components](desktop/ADB-NOTICE.md) and checks their SHA-256 hashes. Re-run staging after changing the APK or cleaning the target directory.

```powershell
cargo test --locked --manifest-path desktop/Cargo.toml
cargo build --release --locked --manifest-path desktop/Cargo.toml
python desktop/stage.py
.\desktop\target\release\tablet-display-desktop.exe
```

Keep the generated tools folder beside the executable. A staged app needs no Python, Gradle or ADB on PATH. Use `python desktop/stage.py --profile debug` for debug builds.

1. Stop the CLI first. Both hosts use loopback ports 7000 and 7001. Connect an unlocked tablet. Expand **USB setup and driver help** to enable debugging and authorize the PC. Choose a tablet if several are connected. Stop the session before switching tablets.
2. Choose **Install Viewer** or **Update Viewer**, confirm the tablet and approve any Android prompt. Then choose **Open Viewer**. Version 0.1.1 or newer offers Open directly. A signing-key conflict requires a build signed with the original key. The app never uninstalls the viewer.
3. Use **Identify** to check which desktop will appear on the tablet. **Automatic** prefers a secondary output and mirrors the main screen if it is the only active display. Choosing a specific DISPLAY number prevents fallback to another screen. Refresh after changing the layout.
4. Choose a quality profile and click **Start Display**. High uses native dimensions. Balanced and Battery saver cap the longer edge at 1440 and 1280 pixels. Custom sets both dimensions explicitly. Measured rates can fall to zero when nothing changes.
5. **Stop Display** ends the session. Turning off touch also releases an active drag. Closing the window can keep the session in the notification area. Click the tray icon or run the executable again to reopen. Right-click the icon for Open, Start Display, Stop Display and Exit.

**Switch to Extend automatically** is off by default. With it enabled, stopping switches Windows to PC screen only and disables **all** secondary displays. Leave it off to preserve the current Windows layout.

Settings and two rotating log files live under `%LOCALAPPDATA%\OldTabletDisplay`. **Diagnostics** can copy recent session activity. Launch preferences apply when you open the app. They do not register a Windows sign-in task. The preview uses the existing USB protocol and is intended for trusted local testing.

## Set up a 1920×1200 virtual display on Windows

1. Check **Device Manager → Display adapters** for other virtual display drivers. If Splashtop's **LuminonCore IDDCX Adapter** creates another active output, disconnect its virtual screen before identifying the new display.
2. Download the signed `VirtualDriverControl-*-x64.exe` from the [Virtual Display Driver releases](https://github.com/VirtualDrivers/Virtual-Display-Driver/releases) and run it from outside this repository. In **Dashboard → Display driver lifecycle**, choose **Download & install** and approve the Windows administrator prompt.
3. Once Control reports **Driver online**, set the virtual display count to **1**. If Windows does not offer **1920 × 1200**, add **1920 × 1200** at **60 Hz** in Control's **Display Modes** panel and apply it.
4. Open **Settings → System → Display**. Use **Identify**, select the new virtual screen, and choose **Extend desktop to this display**. Set **Display resolution** to **1920 × 1200** and **Display orientation** to **Landscape**, then keep the changes. This is the landscape equivalent of the tablet's 1200 × 1920 panel.
5. Run the USB smoke test below. The host lists active displays and selects the first extended output automatically. On the test machine, Windows Settings showed Monitor 2 and the host logged `Selected [2] DISPLAY38`. If you have several extended outputs, use the startup list to choose the 1920×1200 output with `--monitor N`. Once the viewer connects, look for `Encoding 1920x1200 at 10 Mbps`. Move a window onto the extended desktop and check that it appears on the tablet.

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
adb shell am start -n org.oldtabletdisplay.viewer/.MainActivity
```

Move a window on the selected display. Confirm the image follows, fills the available area with preserved aspect ratio, and resumes after leaving and reopening the app. The host logs the display and encoder. Use `adb logcat -s TabletDisplay` to inspect viewer errors.

The host lists active DXGI outputs with the primary first, then other outputs by numeric device suffix. It selects the first non-primary output by default and falls back to primary. `--monitor N` first checks the one-based list index, then the Windows device suffix. For a list of `[1] DISPLAY1` and `[2] DISPLAY38`, both `--monitor 2` and `--monitor 38` select the extended screen. Use `--software` to exercise OpenH264.

Check that both reverse mappings appear. Tap targets near each corner of the video, drag a window by its title bar, and release. Check that touches in any letterbox margins have no effect and that a second finger does not take over a drag.

By default the host checks `adb -d reverse --list` every two seconds and repairs missing or incorrect mappings on the single USB device. Unplug the cable with the viewer open. The tablet should show "Waiting for USB host..." until video resumes. Reconnect, check both mappings again and repeat the drag test without restarting either app.

For manual setup run `adb reverse tcp:7000 tcp:7000` and `adb reverse tcp:7001 tcp:7001` before starting the host with `--skip-adb`. This disables the watcher, so restore both mappings manually after each replug. Ctrl+C stops the host. To remove mappings afterwards, run `adb reverse --remove tcp:7000` and `adb reverse --remove tcp:7001`.

## Optional display switching

The host leaves Windows display settings alone by default. Run `.\host\target\release\old-tablet-display.exe --auto-display` to switch to Extend before monitor discovery and PC screen only on Ctrl+C, including while waiting for USB. This affects **all secondary displays**, even ones active before startup. Unplugging USB keeps Extend active for reconnection. After a forced termination, use Win+P to select PC screen only if needed.

## Video path

The Windows host defaults to the monitor's native resolution at up to 30 fps and a target of 10 Mbps. To try a smaller stream, run

```powershell
.\host\target\release\old-tablet-display.exe --width 1440 --height 900 --bitrate 10 --fps 30
```

Set just one dimension to preserve the monitor's aspect ratio. Setting both stretches the image to the requested size. Dimensions round down to even pixels. Bitrate is in whole Mbps.

The host composites the DXGI hardware pointer onto the BGRA image before rotation, scaling and I420 conversion. Pointer moves trigger updates even on a static desktop. Media Foundation takes NV12 and OpenH264 provides software fallback. Use a release build for latency measurements.

The viewer feeds complete access units to MediaCodec and drains output directly to a SurfaceView. Android 11+ devices with decoder low-latency support enable it. Actual latency depends on capture, encoding, USB transport and the device decoder.

See [protocol.md](docs/protocol.md) for the packet layout.
