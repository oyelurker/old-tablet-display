# Project roadmap

Build an open-source, low-latency USB extended display with real-time touch for older Android tablets with 2 GB of RAM.

## Phase 1 · Video proof of concept (done)

Capture an existing Windows display with DXGI Desktop Duplication. Encode H.264 with Media Foundation hardware encoding and fall back to OpenH264. Stream over TCP at `127.0.0.1:7000` via `adb reverse` with `TCP_NODELAY` on both endpoints. The minimal Kotlin viewer decodes with `MediaCodec` and renders to a `SurfaceView`. Reported viewer memory use is approximately 71 MB PSS.

## Phase 1.5 · Cursor and text clarity (done)

The host composites the DXGI hardware cursor into captured frames and defaults to native-resolution output at 10 Mbps. Host flags override the stream dimensions, bitrate, and frame rate.

## Phase 2A · Virtual display (done)

The open-source Virtual Display Driver (IddCx) provides one 1920×1200 extended desktop at 60 Hz, matching the tablet's 16:10 landscape aspect ratio. The release host captured the virtual output with DXGI and sent hardware-encoded H.264 at a 10 Mbps target over localhost. On the test machine, Windows Settings labeled it Monitor 2 and DXGI named it `DISPLAY38`. The [Windows setup steps](../README.md#set-up-a-19201200-virtual-display-on-windows) explain how to select the assigned output.

## Phase 2B · Smart monitor selection and USB touch input (done)

The host lists active DXGI outputs and automatically selects the first non-primary display, falling back to the primary display when it is the only output. The viewer sends primary-finger touch events over a dedicated `adb reverse` TCP channel at `127.0.0.1:7001`. Windows maps them to the captured display and injects mouse input with `SendInput`. Physical tablet testing confirmed automatic selection of `DISPLAY38`, accurate corner taps, window dragging, and clean logcat output. Viewer memory use held at approximately 89 MB PSS.

## Phase 3 · Daily-driver polish (done)

- **USB recovery.** The host checks the video and touch ADB reverse mappings on ports 7000 and 7001 every two seconds. It restores missing or incorrect mappings after a USB replug. `--skip-adb` disables the watcher for manual setup.
- **Display switching.** With `--auto-display`, the host switches Windows to Extend before selecting a capture output and returns to PC screen only on Ctrl+C. Display topology changes are opt-in. The capture and touch threads use per-monitor DPI awareness to keep their display coordinates aligned.
- **Android reconnect.** The viewer retries after 500 ms, then 1 s, then every 2 s. It shows **Waiting for USB host...** until the decoder sends the first frame to the surface. Video connection logs report state changes, and the touch sender uses a lock and condition for its queue.

Physical testing on the 1920×1200 tablet confirmed video and touch recovery after USB replug without restarting either app. The waiting message appeared during the disconnect and cleared when video resumed. Ctrl+C returned Windows to PC screen only and brought Chrome back to the physical display. The Rust tests, locked release build, and Android debug build with JDK 17 passed. See the [USB smoke test](../README.md#usb-smoke-test) for setup and verification steps.

## Next · Rotation and release packaging (planned)

- **Rotation.** Verify portrait and landscape transitions and keep the touch coordinates aligned with the visible desktop after a rotation.
- **Release packaging.** Document a repeatable build and package the Windows host and Android viewer with setup instructions and prerequisites.
