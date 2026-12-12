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

## Phase 3 · Reliability and releases

Polish automatic reconnection, handle rotation, and package releases.
