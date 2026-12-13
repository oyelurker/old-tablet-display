# USB display protocol (Phase 2B)

Android opens two independent loopback TCP connections via ADB reverse. Both peers enable TCP_NODELAY on both sockets. Video writes never share a TCP send queue with touch.

## Video (Windows to Android)

One Windows listener binds 127.0.0.1:7000. Android connects to 127.0.0.1:7000 via `adb reverse tcp:7000 tcp:7000`. Windows sends video in one direction. Both applications enable TCP_NODELAY.

Each packet starts with a type byte followed by an unsigned 24-bit big-endian payload length (1 through 16,777,215). The length excludes the four-byte header. Each write starts with one contiguous packet. Receivers read exactly four bytes and then exactly the specified payload, independent of TCP segmentation.

| Type | Payload |
| --- | --- |
| 0x01 | Big-endian u16 width, big-endian u16 height, Annex B SPS, Annex B PPS |
| 0x02 | One complete H.264 Annex B access unit, possibly multiple NAL units |

Dimensions are encoded image pixels. For 1280×720 the config payload begins `05 00 02 D0 00 00 00 01 67` for an SPS with header 0x67. Each NAL starts with `00 00 00 01`. Android uses the SPS and PPS including start codes as csd-0 and csd-1.

A session begins with config then an IDR. New parameters trigger fresh config and an IDR. The host emits Constrained Baseline with zero B-frames. Android assigns monotonic local timestamps and renders immediately. No application playback queue is maintained.

The host acquires the latest DXGI image only when ready to encode. While writing, desktop changes accumulate in DXGI and intermediate captures are skipped. A stalled packet write has a 200 ms budget. Failure ends the session because discarding a partial packet would corrupt framing. While the surface exists, the viewer retries after 500 ms, then 1 s, then every 2 s. The first frame sent to the surface resets the delay and hides the waiting message. A new session creates a fresh encoder and decoder.

## Touch (Android to Windows)

Windows listens on `127.0.0.1:7001`. Android connects to `127.0.0.1:7001` via `adb reverse tcp:7001 tcp:7001`. Each event is exactly six bytes, without a length prefix. Read a full record across TCP segment boundaries and discard an incomplete record on disconnect.

| Offset | Field | Encoding |
| --- | --- | --- |
| 0 | action | u8, 0 down, 1 move, 2 up, 3 cancel |
| 1 | pointer_id | u8, always 0 for the primary contact in v1 |
| 2 | norm_x | big-endian u16, 0 left through 65535 right |
| 4 | norm_y | big-endian u16, 0 top through 65535 bottom |

For example, `00 00 FF FF 00 00` presses the top-right pixel. The centered SurfaceView defines the video rectangle. Touches starting in the margins are ignored. Drags clamp to its edges. The sender tracks the original finger until lift or cancellation and may combine consecutive pending moves.

Windows maps each axis to the nearest pixel between the first and last pixels of the captured DXGI rectangle. It subtracts the virtual desktop origin and targets the pixel center in absolute SendInput coordinates. Down and up move the cursor and change the left button state. Cancel releases at the last location. A lost control or video session releases any held button. Reconnect starts with a fresh gesture and never replays queued touches.

Control is unauthenticated. Use a trusted tablet and local machine. Any local client able to reach the control listener can supply mouse input while video is active.
