# Phase 4B verification

13 December 2026 · revision `ded5922` · Windows x64 and Samsung SM-T515, 1920 × 1200 landscape

Frosted Graphite, the two-display icon and the tablet waiting screen were approved. Use the Liquid Glass highlights with an opaque base by default. The native Mica option remains experimental.

## Windows

The [interactive preview](index.html) covers the controls, setup and tablet layouts. Chrome checks at 100%, 125%, 150% and 200% covered navigation and layout. Keyboard focus, reduced motion, reduced transparency and forced colors were checked separately.

The [native probe](windows/Material.cs) uses WPF and DWM to isolate the material cost. It is a temporary design tool. The production desktop stack remains Rust and egui. Run these commands from the repository root with the Windows .NET Framework compiler available.

```powershell
./docs/design/windows/build.ps1
./host/target/design/Material.exe scales
./host/target/design/Material.exe measure
./host/target/design/Material.exe mica measure
```

The PC ran at 120 DPI (125%). The probe rendered the client at 96, 120, 144 and 192 DPI without changing OS settings. Only 125% was tested on a live Windows desktop. The scale check uses WPF bitmap rendering. It does not cover moving a window between physical monitors. The probe checked the DWM backdrop attribute after requesting Mica and honored the Windows transparency setting.

Each measurement used three seconds of warm-up and twelve seconds of process CPU time normalized to all logical processors. With no host, opaque used 89.5 MiB working set and 0.000% CPU. Mica used 86.8 MiB and 0.228% CPU. The CPU values are rounded.

With the Phase 4A engine running in release mode, a moving bar on DISPLAY21 exercised DXGI capture, Media Foundation H.264 encoding at a 10 Mbps target and the tablet viewer. The table uses median per-second engine FPS and three tablet memory samples per condition. The Windows columns cover only the probe process.

| Condition | FPS | Android PSS | Windows working set | Windows idle CPU |
| --- | ---: | ---: | ---: | ---: |
| Probe closed | 24.20 | 93.2 MiB | — | — |
| Opaque | 24.68 | 92.7 MiB | 74.0 MiB | 0.000% |
| Mica | 24.38 | 92.5 MiB | 76.1 MiB | 0.000% |

These are short, sequential samples. The test exercised a moving region with a 30 fps limit. It did not establish sustained 30 fps. Aggregate 3D engine counters returned invalid samples in both visible runs, so they cannot establish GPU parity. Before enabling transparency by default, measure GPU use and input-to-display latency with the actual 4C app, including its hidden tray state. Keep the additional latency below one frame at 30 fps. Compare against Phase 3 under the same workload.

## Android

The first build with hardware-accelerated Android Views reached about 107 MiB streaming PSS. The revised activity draws the static View hierarchy in software. MediaCodec still outputs directly to SurfaceView. No frame copy or decorative animation was added. The waiting overlay is removed from layout on the first decoded frame.

A matched test cold-started each viewer, waited four seconds before starting the same host and motion workload, then collected seven PSS samples per viewer. The installed original viewer measured 92,363 KiB median (90.2 MiB). The revised debug preview measured 91,951 KiB (89.8 MiB). Both the 95 MiB ceiling and the 6 MiB increase limit passed in this comparison. The release APK and 30-minute memory run belong to 4F.

The physical tablet showed the centered waiting screen, expanded connection help, the rendered moving test pattern and the waiting screen after shutdown. Sampled text contrast against the brightest static gradient stops was 12.04:1 for the heading, 9.63:1 for body text and 7.29:1 for help. These checks cover the chosen colors, not arbitrary wallpaper.

Build with JDK 17 and the Android SDK described in the [project README](../../README.md). The preview has its own application ID. Both commands write to the same debug APK output path, so install the preview before rebuilding normally.

```powershell
./android/gradlew.bat -p android -PdesignPreview assembleDebug
adb install -r android/app/build/outputs/apk/debug/app-debug.apk
adb shell am start -n org.oldtabletdisplay.viewer.preview/org.oldtabletdisplay.viewer.MainActivity
```

The regular debug build also passed without the property and retains `org.oldtabletdisplay.viewer` and API 21. Testing left the original app installed alongside Display Preview.

## Icons

[display.svg](../../assets/display.svg) is the editable master. With Node and sharp available, run `node assets/export.cjs`. The app and installer share [app.ico](../../assets/windows/app.ico) at 16 through 256 pixels. [tray.ico](../../assets/windows/tray.ico) simplifies the smallest details at 16 through 64 pixels. The size directories and embedded images were checked, the tray mark was reviewed against light and dark backgrounds, and Windows loaded both files at 16, 20, 24, 32, 40, 48 and 64 pixels.

Android includes five density PNGs from 48 through 192 pixels, an adaptive foreground and a monochrome layer. Android 13 themed icon rendering and actual Windows tray integration still need checks on their respective targets.
