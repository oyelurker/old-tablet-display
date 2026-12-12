# old-tablet-display

Stream a Windows desktop output over USB to a fullscreen Android tablet. To use the tablet as a 16:10 extended desktop, capture a second output from the separately installed Virtual Display Driver. With one active output the tablet mirrors that desktop. The USB stream carries video only.

## Build

Use Windows x64 with stable MSVC Rust, Visual Studio C++ build tools and a Windows SDK. Install Android Platform Tools on PATH, Android SDK Platform 36, Build Tools 35.0.0, and JDK 17 or 21. Set ANDROID_HOME and JAVA_HOME in the build shell.

From the repository root in PowerShell run

```powershell
cargo build --locked --manifest-path host/Cargo.toml
cargo test --locked --manifest-path host/Cargo.toml
cargo build --release --locked --manifest-path host/Cargo.toml
.\android\gradlew.bat -p android assembleDebug
```

## Set up a 1920×1200 virtual display on Windows

1. Check **Device Manager → Display adapters** for other virtual display drivers. If Splashtop's **LuminonCore IDDCX Adapter** creates another active output, disconnect its virtual screen before identifying the new display.
2. Download the signed `VirtualDriverControl-*-x64.exe` from the [Virtual Display Driver releases](https://github.com/VirtualDrivers/Virtual-Display-Driver/releases) and run it from outside this repository. In **Dashboard → Display driver lifecycle**, choose **Download & install** and approve the Windows administrator prompt.
3. Once Control reports **Driver online**, set the virtual display count to **1**. If Windows does not offer **1920 × 1200**, add **1920 × 1200** at **60 Hz** in Control's **Display Modes** panel and apply it.
4. Open **Settings → System → Display**. Use **Identify**, select the new virtual screen, and choose **Extend desktop to this display**. Set **Display resolution** to **1920 × 1200** and **Display orientation** to **Landscape**, then keep the changes. This is the landscape equivalent of the tablet's 1200 × 1920 panel.
5. Run the USB smoke test below. The Windows Settings display number can differ from the `DISPLAYn` suffix that the host uses. To list the active device names and desktop sizes, run the following in a PowerShell window on the Windows desktop.

   ```powershell
   Add-Type -AssemblyName System.Windows.Forms
   [System.Windows.Forms.Screen]::AllScreens | Select-Object DeviceName, Bounds, Primary
   ```

   Use the suffix of the 1920×1200 output. On the Phase 2A test machine, Windows Settings showed Monitor 2 and the device name was `DISPLAY38`, so the command was `.\host\target\release\old-tablet-display.exe --monitor 38`. Once the viewer connects, look for `DISPLAY38: 1920x1200` and `Encoding 1920x1200 at 10 Mbps`. Move a window onto the extended desktop and check that it appears on the tablet.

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

The host prefers `DISPLAY2`, then `DISPLAY1`, then the lowest-numbered active DXGI output. `--monitor N` selects the numeric suffix of a Windows `DISPLAYn` name, for example `--monitor 2` selects `DISPLAY2`. An unavailable output produces `monitor unavailable` when the viewer connects. Use `--software` to exercise OpenH264. For a manually configured tunnel run `adb reverse tcp:7000 tcp:7000` before starting the host with `--skip-adb`. After unplugging USB, restore the reverse mapping or restart the host.

Use Ctrl+C to stop the host and `adb reverse --remove tcp:7000` to remove the mapping.

## Video path

The Windows host defaults to the monitor's native resolution at up to 30 fps and a target of 10 Mbps. To try a smaller stream, run

```powershell
.\host\target\release\old-tablet-display.exe --width 1440 --height 900 --bitrate 10 --fps 30
```

Set just one dimension to preserve the monitor's aspect ratio. Setting both stretches the image to the requested size. Dimensions round down to even pixels. Bitrate is in whole Mbps.

The host composites the DXGI hardware pointer onto the BGRA image before rotation, scaling and I420 conversion. Pointer moves trigger updates even on a static desktop. Media Foundation takes NV12 and OpenH264 provides software fallback. Use a release build for latency measurements.

The viewer feeds complete access units to MediaCodec and drains output directly to a SurfaceView. Android 11+ devices with decoder low-latency support enable it. Actual latency depends on capture, encoding, USB transport and the device decoder.

See [protocol.md](docs/protocol.md) for the packet layout.
