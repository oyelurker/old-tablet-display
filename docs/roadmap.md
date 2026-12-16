# Project roadmap

Build an open-source, low-latency USB extended display with real-time touch for older Android tablets with 2 GB of RAM.

## Phase 1 · Video proof of concept (done)

Capture an existing Windows display with DXGI Desktop Duplication. Encode H.264 with Media Foundation hardware encoding and fall back to OpenH264. Stream over TCP at `127.0.0.1:7000` via `adb reverse` with `TCP_NODELAY` on both endpoints. The minimal Kotlin viewer decodes with `MediaCodec` and renders to a `SurfaceView`. Reported viewer memory use is approximately 71 MB PSS.

## Phase 1.5 · Cursor and text clarity (done)

The host composites the DXGI hardware cursor into captured frames and defaults to native-resolution output at 10 Mbps. Host flags override the stream dimensions, bitrate, and frame rate.

## Phase 2A · Virtual display (done)

The open-source Virtual Display Driver (IddCx) provides one 1920×1200 extended desktop at 60 Hz, matching the tablet's 16:10 landscape aspect ratio. The release host captured the virtual output with DXGI and sent hardware-encoded H.264 at a 10 Mbps target over localhost. On the test machine, Windows Settings labeled it Monitor 2 and DXGI named it `DISPLAY38`. The [Windows setup steps](development.md#set-up-a-19201200-virtual-display-on-windows) explain how to select the assigned output.

## Phase 2B · Smart monitor selection and USB touch input (done)

The host lists active DXGI outputs and automatically selects the first non-primary display, falling back to the primary display when it is the only output. The viewer sends primary-finger touch events over a dedicated `adb reverse` TCP channel at `127.0.0.1:7001`. Windows maps them to the captured display and injects mouse input with `SendInput`. Physical tablet testing confirmed automatic selection of `DISPLAY38`, accurate corner taps, window dragging, and clean logcat output. Viewer memory use held at approximately 89 MB PSS.

## Phase 3 · Daily-driver polish (done)

- **USB recovery.** The host checks the video and touch ADB reverse mappings on ports 7000 and 7001 every two seconds. It restores missing or incorrect mappings after a USB replug. `--skip-adb` disables the watcher for manual setup.
- **Display switching.** With `--auto-display`, the host switches Windows to Extend before selecting a capture output and returns to PC screen only on Ctrl+C. Display topology changes are opt-in. The capture and touch threads use per-monitor DPI awareness to keep their display coordinates aligned.
- **Android reconnect.** The viewer retries after 500 ms, then 1 s, then every 2 s. It shows **Waiting for USB host...** until the decoder sends the first frame to the surface. Video connection logs report state changes, and the touch sender uses a lock and condition for its queue.

Physical testing on the 1920×1200 tablet confirmed video and touch recovery after USB replug without restarting either app. The waiting message appeared during the disconnect and cleared when video resumed. Ctrl+C returned Windows to PC screen only and brought Chrome back to the physical display. The Rust tests, locked release build, and Android debug build with JDK 17 passed. See the [USB smoke test](development.md#usb-smoke-test) for setup and verification steps.

## Phase 4 · Desktop app and signed Android viewer (planned)

**Start with [4A](#4a).** The last verified Phase 3 revision is `25389b8`. Keep it as the comparison point for performance, touch accuracy, USB recovery and shutdown.

**Goal for v1.0.** A first-time user installs the Windows app, chooses Extend or Mirror, connects a tablet with a USB data cable, authorizes USB debugging, installs the viewer from the app and clicks **Start Display**. Subsequent sessions reuse the saved settings. The normal flow requires no terminal, PATH changes or manual driver configuration files.

USB debugging and the tablet's authorization prompt are part of first-time setup. Explain both in the wizard. The Windows app runs as a standard user and requests elevation only for driver installation. Streaming works offline once setup is complete.

### Milestone tracker

Work down the table in order, or follow the prerequisites for independent work. Mark a milestone complete after its verification steps pass. Record the tested revision, hardware, results and any remaining limitations alongside it.

| Done | Milestone | Requires | Deliverable |
| --- | --- | --- | --- |
| [ ] | [4A · Shared engine](#4a) | Phase 3 | Restartable Rust library and compatible CLI |
| [x] | [4B · Design and identity](#4b) | Phase 3 | Approved layouts, icon and design rules |
| [ ] | [4C · Windows desktop app](#4c) | 4A, 4B | Working GUI and tray on the existing test setup |
| [ ] | [4D · USB onboarding](#4d) | 4C | Device discovery, local ADB and viewer installation |
| [ ] | [4E · Display setup](#4e) | 4C | Guided driver setup and safe layout restoration |
| [x] | [4F · Android release viewer](#4f) | 4B | Lightweight signed APK and rotation validation |
| [x] | [4G · Session security and reliability](#4g) | 4D, 4E, 4F | Paired, tested Windows and Android beta builds |
| [ ] | [4H · Packaging and distribution](#4h) | 4G | Installable v1.0 release candidate and public release checklist |
| [x] | [4I · Liquid Obsidian](#4i) | 4H | Windows dashboard and shared glass icon |

### Architecture and decisions

| Area | Decision and rationale |
| --- | --- |
| Windows GUI | Use `egui`/`eframe` with `wgpu`, `tray-icon` and the existing `windows` crate. This keeps the small control app in Rust. Budget for custom styling, keyboard navigation, screen-reader support and DPI testing. Tauri v2 offers CSS styling, integrated tray support and packaging, with a WebView2 runtime and a second UI toolchain. |
| Engine | Add a library target to `host/`. Keep the CLI in `host/src/main.rs`. Put the GUI in `desktop/` with a local dependency on the library. Preserve the existing host build path and lockfile during extraction. |
| Threading | Keep DXGI, COM, Media Foundation and encoding on their owning worker. Use independent touch and ADB workers. Pass commands, state changes and aggregated metrics through bounded channels. Video frames go directly to the transport. |
| Settings and diagnostics | Store versioned per-user settings with `serde` and TOML. Use bounded, rotating local logs and redact device identifiers in exports. Keep credentials out of settings and logs. |
| Android | Keep Kotlin, Android Views/XML, API 21 support, `SurfaceView` and direct `MediaCodec` output. Exclude Compose, WebView, animation libraries and extra video copies. |
| Compatibility | Keep the [existing wire protocol](protocol.md) through 4F. Design the authenticated protocol migration early and introduce it on both sides in 4G. |
| Distribution | Make a per-user NSIS installer the primary Windows download. Also provide a portable ZIP and a signed Android APK. Preserve the CLI for contributors and advanced users. |

<a id="4a"></a>
### 4A · Extract a restartable streaming engine

**Phase 3 baseline, 13 December 2026.** The existing release host ran with `--auto-display` on the Samsung SM-T515 setup. The only secondary display was `DISPLAY21` at 1920×1200. The host had the AMD H.264 encoder loaded. Three streaming PSS samples were 87,718, 87,734 and 87,738 KiB (median 85.7 MiB). On one physical replug the tablet logged ADB authorization at 14:50:23.888 and video connected at 14:50:33.617, a 9.73 s gap. Both reverse mappings returned. This single sample exceeds the proposed 5 s target. The running executable predates the documentation commit. A clean build of `25389b8` passed the locked release build and nine default tests.

- [x] Move session orchestration out of `main.rs` into `host/src/lib.rs` and `host/src/engine/`. Keep CLI flag parsing, console output and Ctrl+C handling in the CLI. Preserve existing flags and defaults.
- [x] Expose display enumeration, device discovery, validated configuration, Start, Stop, current status, statistics and event subscriptions. Return display metadata to callers and open capture resources on the worker.
- [x] Model idle, checking prerequisites, setup required, waiting for USB, authorizing, waiting for viewer, streaming, reconnecting, stopping and recoverable error states. Accept Stop from every active state. Ignore late events from earlier sessions.
- [x] Replace the global stop flag in `display.rs` with per-session cancellation. Retain worker handles. Make listener accepts, touch reads, ADB subprocesses and retry waits interruptible. Make repeated Stop safe.
- [x] On Stop or partial startup failure, release held mouse input, close connections, join workers, release codec and capture resources, balance COM and Media Foundation startup, then restore session-owned display changes. Report cleanup failures.
- [x] Add regression tests for repeated startup, partial failure, cancellation while waiting and port reuse. Retain the software loopback and monitor-selection tests.

**Engine verification at `0947eb1`.** The locked release build and all 16 tests passed on Windows, including interactive desktop tests. Run `cargo test --locked --manifest-path host/Cargo.toml -- --include-ignored` from an interactive Windows desktop. The restart test used one process and 20 cycles on isolated loopback ports, stopped with a partial touch packet, checked for outstanding session references and rebound both ports each time. A separate test captured `DISPLAY21` with Media Foundation, streamed to a local receiver at 640 pixels wide and verified button release on Stop with a simulated mouse. The USB wait test exercised cancellation without unplugging hardware.

**Tablet verification at `0947eb1`.** The release CLI with `--auto-display` selected `DISPLAY21` and encoded 1920×1200 at a 10 Mbps target with Media Foundation. Ctrl+C exited with code 0, restored one display and allowed immediate rebinding of 7000 and 7001. The next launch encountered a disconnected tablet and restored both ADB mappings on connection. The user confirmed video and touch. ADB authorization to video took 3.74 s (14:59:13.815 to 14:59:17.557). This was a startup during a replug, so it is not a like-for-like speed comparison. Streaming PSS was 88,033, 88,710 and 88,718 KiB (median 86.6 MiB). Three host samples showed 26 threads each. On the second shutdown, Windows reported the left button down on the secondary display immediately before Ctrl+C and up after exit and one second later. One display remained and both production ports rebound again.

**Remaining checks.** Repeat a full unplug/replug while the same Phase 4A process is already streaming and stop the host while the physical tablet is absent. The automated cancellation test covers the wait primitive. The ten-cycle recovery and two-hour endurance checks remain part of release validation.

**Verify** with a locked release build and Rust tests. Run 20 Start/Stop cycles in one process. Stop while waiting for USB, while streaming and during a drag. Verify both ports can be rebound, the button is released, worker counts settle and the Phase 3 CLI smoke test still passes.

<a id="4b"></a>
### 4B · Define the visual design and application identity

**Approved on 13 December 2026.** Frosted Graphite with Liquid Glass accents, the two-display icon and the Android waiting screen were approved at `ded5922`. See the [preview](design/index.html), [design rules](design/README.md) and [verification report](design/verification.md). On the SM-T515, matched cold-start median streaming PSS was 89.8 MiB versus 90.2 MiB for the installed original viewer. Native Mica remains optional. Keep the default opaque until reliable GPU and end-to-end latency measurements pass in the actual desktop app.

- [x] Compare Frosted Graphite, Native Fluent and Minimal OLED concepts for the Windows control window, first-run wizard and Android waiting screen. Start with Frosted Graphite and familiar Windows controls.
- [x] Document shared colors, typography, spacing, focus indicators, light/dark themes, high contrast and reduced motion. Try graphite `#101218`, cyan `#58D8FA`, indigo `#8B93FF` and mint `#52DEAA`. Use Segoe UI on Windows and system Roboto on Android. Pair status colors with text.
- [x] Create an original two-display icon with a USB connection motif. Keep the editable master in `assets/` and export Windows application, installer and tray sizes plus Android adaptive, legacy and monochrome variants.
- [x] Prototype optional Windows Mica with an opaque fallback. On Android use static XML gradients, vector artwork and subtle highlights. Limit transitions to roughly 160–240 ms and stop decorative animation during streaming.

**Design resources.** Evaluate Superdesign for concepts, [Impeccable](https://www.skills.sh/pbakaus/impeccable/impeccable) for visual review, [Desktop UI Design](https://www.skills.sh/bateau84/skills/desktop-ui-design) for window behavior and [Android Design Guidelines](https://www.skills.sh/ehmo/platform-design-skills/android-design-guidelines) for mobile conventions. These are optional design aids.

**Verify** layouts at 100%, 125%, 150% and 200% Windows scaling and at 1920×1200 on the tablet. Check small tray icons, keyboard focus, readable contrast and reduced motion. Select one design for both platforms. Apply the [performance checks](#performance) before enabling glass effects by default.

<a id="4c"></a>
### 4C · Ship a working Windows control window and tray

**In progress.** The original 4C build used the Phase 3 setup. The [desktop preview](development.md#windows-desktop-preview) now includes the 4D USB workflow.

- [x] Build a resizable single-instance desktop app with a starting size around 760×540 logical pixels. Use the existing Phase 3 ADB and driver setup for this milestone. Keep the release GUI console-free.
- [x] Show the selected device, connection state, display, quality, automatic display toggle and one primary Start/Stop button. Show touch and encoder status. Distinguish measured FPS and bitrate from configured limits, especially on a static desktop.
- [x] Offer display identification, touch enablement, hardware encoding preference, custom quality, theme, launch preferences and diagnostics. Persist choices and revalidate saved devices and displays at startup.
- [x] Route tray commands through the UI event loop. Support Open, Start, Stop and Exit. Explain close-to-tray behavior on first use. Wake a hidden window on tray activation or a second launch. Keep Exit available while disconnected.
- [ ] Use a status-driven interface with a specific recovery action for each failure. Keep the GUI responsive while the engine starts, stops or retries.

| Preset | Example output on the test tablet | Target bitrate | Maximum FPS |
| --- | --- | --- | --- |
| High (default) | Native 1920×1200 | 10 Mbps | 30 |
| Balanced | 1440×900 | 8 Mbps | 30 |
| Battery Saver | 1280×800 | 5 Mbps | 24 |
| Custom | User-selected dimensions | Configurable | Configurable |

Scale presets to the source aspect ratio and use even dimensions. Keep automatic display switching opt-in. Until 4E, explain that the existing PC-screen-only cleanup affects all secondary monitors.

**Verify** each preset, monitor selection, settings persistence, minimize/restore, second launch, USB replug, repeated Start/Stop and Exit from the tray. Check keyboard navigation, Narrator and mixed-DPI monitors. Compare GUI performance with the CLI baseline.

#### Preview checks

- On the SM-T515, the release app streamed a moving test bar from the explicitly selected extended output `DISPLAY21`. All four presets connected video and touch with hardware encoding. The three fixed profiles matched the table. Custom used 960×600 at 6 Mbps with a 25 FPS limit.
- On High, the test bar returned after a physical USB replug in the same session. Both channels reconnected. One sample took 4.46 seconds from ADB authorization to the first frame, excluding USB enumeration. These live checks preceded the final tray and styling changes.
- With USB disconnected, the updated release passed minimize and restore, close to tray, reopening via second launch, Start and Stop, starting while hidden, reopening during a session and tray Exit while waiting for USB. Exit returned zero and released ports 7000 and 7001.
- All 17 host tests and three desktop tests passed, including profile validation, settings round-trip and Tab/Space operation of the switches in both themes.

Idle samples while waiting for USB used a three-second warm-up and eight seconds of CPU measurement across all logical processors. Working set was sampled at the end.

| Windows host | CPU | Working set |
| --- | ---: | ---: |
| Phase 4A CLI | 0.125% | 11.05 MiB |
| Desktop visible, opaque | 0.225% | 158.51 MiB |
| Desktop hidden in tray | 0.150% | 36.94 MiB |

**Remaining checks.** The visible window exceeds the 100 MB additional memory budget by using 147.46 MiB above the CLI. Profile the renderer and repeat the comparison under streaming load. Verify full keyboard navigation, Narrator and mixed-DPI transitions on Windows. Keep native transparency disabled pending the [performance checks](#performance).

<a id="4d"></a>
### 4D · Manage ADB and guide tablet setup

- [x] Select a pinned, redistributable ADB build. Verify the executable, DLLs and linked dependencies individually. Record source revisions, hashes, licenses, attribution and required NOTICE files. Review [Android SDK terms §§3.4–3.5](https://developer.android.com/studio/terms) and the [AOSP ADB build](https://android.googlesource.com/platform/packages/modules/adb/%2B/refs/heads/main/Android.bp) before bundling.
- [x] Package `adb.exe`, `AdbWinApi.dll`, `AdbWinUsbApi.dll` and any additional dependencies required by that build under `tools/adb/`. Resolve the executable by absolute installation path. Test on a PC without Platform Tools.
- [x] Extend `host/src/adb.rs` to distinguish missing, unauthorized, offline and ready devices. Prompt for selection when several are present and target the selected serial consistently. Preserve replug recovery, coexist with other ADB users and clean up only app-owned mappings.
- [x] Guide the user through a data cable, Developer Options, USB debugging, computer authorization and OEM driver help. Offer **Install Viewer**, **Update Viewer** or **Open Viewer** according to the detected package and version. Require consent before installing.
- [x] Exercise installation with a development APK until 4F supplies the signed viewer. Handle signature conflicts explicitly and preserve user data unless the user chooses removal.

**Verify** on a clean Windows account with no ADB on PATH. Cover an unauthorized tablet, missing USB driver, two devices, a pre-existing ADB server, missing or outdated viewer and USB replug. Confirm the selected tablet receives both mappings and the user can start video without a shell.

#### Phase 4D preview verification

- The [staging script](../desktop/stage.py) verifies ten MSYS2 archives, the x64 ADB executable, 57 DLLs and package licenses against the [lockfile](../desktop/adb.lock.json). See [component provenance](../desktop/ADB-NOTICE.md) for source versions and upstream notices. This is a local preview build. Review static library redistribution requirements before publishing binaries.
- With only Windows and System32 on the child process PATH, the staged ADB 37.0.0 client used the existing server. A second test started and stopped a separate bundled server on port 15543. The original server stayed running.
- On an authorized Samsung SM-T515, the desktop controller detected viewer 0.1.0, performed a consented in-place upgrade to 0.1.1 and opened it. Android reported version code 2. The release GUI streamed the moving test pattern on DISPLAY21 at 1920×1200 with Media Foundation. Both reverse mappings were present. USB replug recovered video and touch in the same session. Exit returned zero, left no reverse mappings, and freed ports 7000 and 7001. The test harness restored PC-only mode.
- 17 host/CLI and six desktop tests passed. Three interactive host tests were excluded. Simulated cases covered no device, offline and unauthorized states, two tablets, target loss, absent and outdated viewers, signature errors and protection of existing or changed mappings.

**Remaining physical checks.** Run on a fresh Windows account without Platform Tools, including missing OEM driver and first authorization, two physical tablets and a fresh viewer installation. The PATH-isolated test used the existing Windows account and USB driver. Keep the verification milestone open until these checks pass.

<a id="4e"></a>
### 4E · Guide virtual display setup and restore the desktop

- [ ] Offer **Extend** and **Mirror**. Mirror uses an existing display and skips virtual driver installation.
- [ ] Use SetupAPI or Configuration Manager to identify the supported IddCx adapter by verified hardware identity. Check installation, enabled state and health. Use Windows display configuration APIs to distinguish active and inactive targets. Treat `DISPLAY38` as a machine-specific example.
- [ ] With consent, obtain a pinned [official Virtual Driver Control release](https://github.com/VirtualDrivers/Virtual-Display-Driver/releases). Verify its expected hash and publisher signature, launch the supported setup flow, handle cancellation and recheck the adapter. Elevate only the installation step.
- [ ] Save the original display paths and modes before changing them. Activate the intended virtual target, select a supported mode and wait for stable enumeration before capture. Preserve physical monitors and existing user arrangements.
- [ ] On Stop, Exit or failed startup, undo app-owned changes. Respect manual layout changes made during streaming. Save a crash recovery record, offer restoration on next launch and add **Restore Displays** to the tray. Clear the record after successful recovery.

**Verify** with missing, disabled and active drivers, a cancelled installation, another virtual driver, one and multiple physical monitors, and a manual layout change. Test normal exit and forced termination followed by recovery. Verify Chrome returns to a visible display and other physical screens stay usable.

<a id="4f"></a>
### 4F · Polish and sign the Android viewer

- [x] Replace the plain waiting label with a lightweight XML layout over the existing centered `SurfaceView`. Include the icon, connection status, a short USB debugging hint and expandable setup help. Show only states the viewer can observe. Keep detailed ADB authorization guidance on Windows.
- [x] Fade out the waiting layout when the first decoded frame reaches the surface, then set it to `GONE`. Stop decorative animations and enable touch only inside the rendered video. Restore the waiting state promptly after a disconnect.
- [x] Preserve decoder reuse where possible, bounded retries, state-transition logging and immersive fullscreen behavior. Test backgrounding, surface recreation and reconnects for stale callbacks and leaked workers.
- [x] Keep landscape as the initial default. Test portrait and landscape transitions, aspect ratio, letterbox margins and touch alignment before enabling portrait support. Record any remaining orientation restrictions in release notes.
- [x] Retain `org.oldtabletdisplay.viewer`. Build with JDK 17 scoped to Gradle. Increment version codes, keep the release keystore outside the repository, back it up securely and supply protected signing credentials. Test shrinking before enabling it.
- [x] Build `assembleRelease`, verify with [apksigner](https://developer.android.com/tools/apksigner), and record the certificate fingerprint and APK SHA-256. Document the one-time debug-to-release signature migration and test updates using the same [release signing key](https://developer.android.com/studio/publish/app-signing).

**Verify** cold start, first-frame transition, background/resume, corner taps, drags, ten USB reconnects, release installation and an in-place signed upgrade. Run a 30-minute memory comparison on the 2 GB tablet. Retest the Windows installation flow with the signed APK.

**Phase 4F verified on 14 December 2026.** Signed viewer 0.1.4 (code 5) passed in-place updates, rendering, lifecycle, touch and ten ADB transport reconnects on the SM-T515. Median PSS was 75.2 MiB over 30 minutes. See the [release record](../android/RELEASE.md) for the certificate, checksums, one-time debug migration, orientation checks and remaining physical cable tests.

<a id="4g"></a>
### 4G · Secure sessions and validate reliability

The [v2 protocol](protocol.md) requires pairing. See the [signed viewer results](../android/RELEASE.md) and [two-hour samples](verification/4g-memory.csv).

- [x] Review pairing and key storage against the API 21 minimum. Specify a versioned handshake using a reviewed cryptographic implementation, explicit user consent and fresh session credentials. Bind video and touch to the same authorized tablet.
- [x] Keep listeners on loopback. Reject unrelated, stale or mismatched sessions. Explain incompatible host/viewer versions and provide an update path. Prevent silent fallback to unauthenticated control.
- [x] Enforce the touch toggle in the host. Release a held button immediately on disable, disconnect or shutdown. Keep pairing secrets and identifying information out of exported logs.
- [x] Test sleep/resume, display changes, decoder failure, interrupted pairing and recovery. Update the protocol documentation alongside both implementations.

**15 December 2026** · Pairing, interrupted pairing, reconnect, stale and unrelated clients, drag release, legacy rejection, display size changes, decoder setup failure and a two-hour stream passed. The tablet recovered on Home/resume and ADB reconnect. Secure-lock sleep/wake passed on the SM-T515. Android rendered video again and the host reauthenticated touch without a second prompt. Stop cleared both listeners, reverse mappings and the pending layout.

<a id="4h"></a>
### 4H · Package and distribute v1.0

- [x] Add `packaging/windows/` and tagged GitHub Actions builds for the Rust host, desktop app and Android viewer. Pin build tools, protect signing secrets and document how contributors can build locally.
- [x] Produce a per-user x64 NSIS installer with shortcuts, local ADB, signed viewer APK, notices, upgrade handling and uninstaller. Offer a portable ZIP with the same runtime dependencies. Explain that Extend still needs an installed driver.
- [ ] Sign and verify Windows artifacts when a signing identity is available. Publish the signing status, APK certificate fingerprint and SHA-256 checksums. Review current [Android distribution requirements](https://developer.android.com/developer-verification/guides/faq) for direct APK downloads.
- [ ] Audit third-party notices, ADB and driver provenance, and the [OpenH264 distribution terms](https://www.openh264.org/faq.html) for the actual linked build. Record the review alongside the dependency versions.
- [ ] Test upgrades and uninstallation. Stop active sessions, restore app-managed displays, remove owned shortcuts and mappings, offer settings removal and preserve shared drivers and unrelated ADB installations.
- [ ] Prepare GitHub release assets including the Windows installer, portable ZIP, Android APK, CLI ZIP, checksums and third-party notices. Publish screenshots, a quick start, troubleshooting, hardware compatibility, release notes, security reporting and contributor guidance.

**Local 1.0.0-rc.1 candidate, 15 December 2026.** [Packaging and verification](../packaging/windows/README.md) produced the installer, portable and CLI archives, signed viewer, notices and checksums. Both ZIPs passed all 90 file checks each. The isolated installer passed installation, same-payload version upgrade, preservation of unrelated files and removal. The extracted portable GUI exited normally on the setup signal while idle. Screenshots use an example tablet. No release has been published.

**Still open.** Exercise CI on GitHub with the approved viewer URL, resolve [distribution review items](../packaging/windows/DISTRIBUTION.md), decide Windows signing, test an actual prior build and active-session upgrade, and run first-time user validation. See [security reporting](../SECURITY.md) and [contributor instructions](../CONTRIBUTING.md).

**Verify** on a clean Windows installation. Have a first-time user install, authorize, extend, reconnect and stop using only the shipped UI and instructions. Repeat in mirror mode. Verify offline operation after setup, upgrade from the previous candidate and uninstall cleanly.

<a id="4i"></a>
### 4I · Liquid Obsidian

The [Display](guide/display.png) and [Settings](guide/settings.png) captures use example device data. The dark glass backdrop and monitor artwork are embedded images. The title bar, controls and status are rendered in egui. Smaller windows stack controls and hide the decorative illustration. Light mode remains available. The viewer now uses the shared mark for the launcher and waiting screen.

Version 1.0.0-rc.2 includes viewer 0.2.1. Desktop checks cover mode selection, session locking and keyboard activation. Repeat the physical tablet, pairing and display recovery checks on this build before release. The 4H distribution gates still apply.

### 4J · Beta documentation

Merged the new README, device report template and [developer guide](development.md).

### 4K · First public beta preparation

**16 December 2026 · 1.0.0-beta.1 · local candidate only.** Both Windows archives contain the signed 0.2.2 viewer. The Windows executables are unsigned. See [test evidence and release blockers](verification/4k-beta.md). The earlier rc.2 archives still contain viewer 0.2.1 and should stay archived.

- [x] Build and verify both Windows packages, the CLI, the signed viewer, checksums and notices.
- [x] Exercise Mirror, Extend, touch, reconnect and early Stop on the SM-T515 with the packaged CLI.
- [x] Upgrade the isolated rc.1 installation, check installed hashes and uninstall.
- [ ] Complete clean-PC and active upgrade checks with the final Windows GUI.
- [x] Use Windows encoders for both paths, include ADB source and relinking materials, and disclose unsigned Windows status.
- [ ] Validate the Android distribution route, check the final source delivery, verify hosted CI and approve publication.

<a id="performance"></a>
### Performance and release checks

These are proposed targets. Record measured results for each candidate using the same PC, tablet, workload, resolution, encoder and warm-up period as the baseline. Use a moving desktop for throughput tests and a static desktop for idle measurements.

| Measure | Target | How to check |
| --- | --- | --- |
| Video | Native 1920×1200, 10 Mbps target, up to 30 fps | Confirm hardware encoding, sharp text, cursor and touch. Exercise software fallback separately. |
| Android memory | Median streaming PSS ≤95 MB and ≤6 MB above the measured baseline | Sample `dumpsys meminfo org.oldtabletdisplay.viewer` repeatedly after warm-up. Investigate sustained readings over 100 MB or continuous growth. |
| Android rendering | Zero new frame copies and zero decorative animation during video | Inspect the decoder-to-surface path and profile the release APK. |
| Windows UI overhead | Under 1% idle CPU on the test PC and under 100 MB additional memory | Compare CLI, hidden tray, visible opaque GUI and visible glass GUI under matching workloads. |
| Latency | Less than one additional frame relative to Phase 3 | Compare repeated input-to-display measurements. At 30 fps one frame is about 33 ms. |
| Glass effects | Meet the same latency and resource targets as the opaque UI | Compare capture rate, GPU utilization and encoder load. Default to opaque surfaces if effects cause a regression. |
| USB recovery | Resume within 5 seconds after ADB becomes available under normal conditions | Time ten unplug/replug cycles and verify video and touch each time. |
| Lifecycle | 20 Start/Stop cycles and a two-hour stream | Check ports, worker counts, memory, display restoration and held-button cleanup. |
| Onboarding | Zero terminal commands for the end user | Observe an independent first-time setup on a clean Windows account. |

### Version 2 idea · Guided USB installation

Consider a single **Set up tablet** action in Windows that guides users through USB debugging and device authorization, then offers to install or update and open the viewer. Reuse the signed APK already bundled with Windows so slow tablets can stay offline and skip GitHub. Keep Android consent prompts and let users decline. Evaluate this flow on a low-end tablet before committing to it.

### Version 2 idea · Remember trusted devices

Keep the eight-digit check on both screens for first-time pairing. Offer **Remember this device** on both devices. If both sides opt in, verify their saved identities on each new connection. After that, clicking **Start Display** on Windows should connect the trusted pair without another prompt. Reconnect automatically after a brief USB interruption during an active session.

Add **Settings → Trusted Devices** on both devices so either side can forget a pairing. Require confirmation on both screens again for unknown devices, changed identities or revoked trust. Keep session-only pairing when either side opts out.

### Later candidates

Revisit Wi-Fi, audio, multiple tablets, stylus pressure, HEVC/AV1, high-refresh streaming, automatic updates and alternatives to USB debugging after v1.0. Keep custom display driver development, cloud accounts and remote internet access outside Phase 4.
