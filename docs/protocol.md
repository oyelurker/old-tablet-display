# Phase 1 video protocol

One Windows listener binds 127.0.0.1:7000. Android connects to 127.0.0.1:7000 via `adb reverse tcp:7000 tcp:7000`. Windows sends video in one direction. Both applications enable TCP_NODELAY.

Each packet starts with a type byte followed by an unsigned 24-bit big-endian payload length (1 through 16,777,215). The length excludes the four-byte header. Each write starts with one contiguous packet. Receivers read exactly four bytes and then exactly the specified payload, independent of TCP segmentation.

| Type | Payload |
| --- | --- |
| 0x01 | Big-endian u16 width, big-endian u16 height, Annex B SPS, Annex B PPS |
| 0x02 | One complete H.264 Annex B access unit, possibly multiple NAL units |

Dimensions are encoded image pixels. For 1280×720 the config payload begins `05 00 02 D0 00 00 00 01 67` for an SPS with header 0x67. Each NAL starts with `00 00 00 01`. Android uses the SPS and PPS including start codes as csd-0 and csd-1.

A session begins with config then an IDR. New parameters trigger fresh config and an IDR. The host emits Constrained Baseline with zero B-frames. Android assigns monotonic local timestamps and renders immediately. No application playback queue is maintained.

The host acquires the latest DXGI image only when ready to encode. While writing, desktop changes accumulate in DXGI and intermediate captures are skipped. A stalled packet write has a 200 ms budget. Failure ends the session because discarding a partial packet would corrupt framing. The viewer reconnects after 500 ms while the surface exists. A new session creates a fresh encoder and decoder.
