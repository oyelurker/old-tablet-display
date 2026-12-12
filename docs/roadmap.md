# Project roadmap

Build an open-source, low-latency USB extended display with real-time touch for older Android tablets with 2 GB of RAM.

## Phase 1 · Video proof of concept (done)

Capture an existing Windows display with DXGI Desktop Duplication. Encode H.264 with Media Foundation hardware encoding and fall back to OpenH264. Stream over TCP at `127.0.0.1:7000` via `adb reverse` with `TCP_NODELAY` on both endpoints. The minimal Kotlin viewer decodes with `MediaCodec` and renders to a `SurfaceView`. Reported viewer memory use is approximately 71 MB PSS.

## Phase 1.5 · Cursor and text clarity (next)

Composite the DXGI hardware cursor into captured frames. Add host flags for native-resolution capture output and higher bitrate encoding, including 10 Mbps, to eliminate text blur.

## Phase 2 · Virtual display and touch

Build an open-source Windows virtual display driver with IddCx. Match the tablet's native 16:10 aspect ratio to fill the screen without black bars. Send touch events over a dedicated reverse TCP socket and inject them on Windows via `SendInput` or `InjectTouchInput`.

## Phase 3 · Reliability and releases

Polish automatic reconnection, handle rotation, and package releases.
