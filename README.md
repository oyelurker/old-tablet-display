# old-tablet-display

Stream an existing Windows desktop output over USB to a fullscreen Android tablet. Phase 1 is video only. For an extended desktop, enable Extend in Windows and select an existing second display. With one active output the tablet mirrors that desktop. This release does not install a virtual display driver.

## Build

Use Windows x64 with stable MSVC Rust, Visual Studio C++ build tools and a Windows SDK. Install Android Platform Tools on PATH, Android SDK Platform 36, Build Tools 35.0.0, and JDK 17 or 21. Set ANDROID_HOME and JAVA_HOME in the build shell.

From the repository root in PowerShell run

```powershell
cargo build --locked --manifest-path host/Cargo.toml
cargo test --locked --manifest-path host/Cargo.toml
cargo build --release --locked --manifest-path host/Cargo.toml
.\android\gradlew.bat -p android assembleDebug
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

The host prefers DISPLAY2, then DISPLAY1, then the first available output. Use `--monitor 1` to override it or `--software` to exercise OpenH264. For a manually configured tunnel run `adb reverse tcp:7000 tcp:7000` before starting the host with `--skip-adb`. After unplugging USB, restore the reverse mapping or restart the host.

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
