# USB display protocol v2 (Phase 4G)

Windows listens only on IPv4 loopback. Android connects through ADB reverse. The two TCP sockets use TCP_NODELAY and separate TLS connections so video writes never queue ahead of touch. Update both applications together. There is no plaintext fallback.

## Trust and storage

Each Start Display creates a fresh P-256 signing key and self-signed localhost certificate with rcgen. The Windows endpoint uses rustls with ring. Android uses the platform SSLSocket, SecureRandom and SHA-256, with TLS 1.2 available for API 21 and TLS 1.3 where supported. The negotiated suite must be supported by both endpoints. Windows disables session caching and TLS 1.3 tickets.

The viewer deliberately uses a private trust manager for these sockets only. It requires one time-valid, self-signed leaf and verifies its signature. That check alone cannot identify the host. For initial video pairing the two users' confirmations of the same short code authenticate the certificate. For resumed video the viewer compares the SHA-256 of the DER leaf against the saved fingerprint before sending the ticket. Touch enforces the pin during the handshake. No system-wide trust changes or persistent keys are required on API 21.

The host remembers a single 32-byte random resume ticket for this Start Display. The viewer holds the fingerprint and ticket in process memory across surface recreation. Stop discards the host identity and ticket. After viewer process loss, restart Display and pair again. A new pairing replaces the old viewer ticket. The ticket, signing key and touch grants never enter application logs, settings or backups. The comparison code is displayed in the UI or interactive CLI, so avoid sharing terminal transcripts.

This protects against unrelated local clients, stale grants and passive observers. The eight-digit comparison requires active human verification on **both** screens. Reject unexpected requests or different digits. Do not repeatedly approve retries. A compromised endpoint, a malicious ADB administrator, denial of service and users blindly approving mismatches are outside this model. The pairing exchange is project-specific and has not received an independent security audit.

## Handshake

Values below are raw bytes. Single quoted characters are one ASCII byte. Fixed-length fields must be read in full across TLS records.

1. The host sends plaintext `7f 00 00 02` on each accepted channel. This is an unknown packet type to the old viewer. Close on a different preface. Android is the TLS client. After TLS it repeats those four bytes followed by 'V' on port 7000 or 'T' on port 7001. Reject a different version or role. The host drops touch before video authorization.
2. On first video, the host sends 'P' and SHA-256(H) for a fresh random 32-byte H. Android returns a fresh random 32-byte A. The host reveals H. The viewer verifies the commitment before showing a prompt. Committing before A prevents the host choosing H after seeing A.
3. Both compute SHA-256(SHA-256(leaf DER) || H || A). Interpret the first four bytes as an unsigned big-endian integer, take modulo 100000000 and display eight decimal digits with leading zeros. A Windows response applies only to this full digest. Android sends `01` on approval. Rejection, disconnect, timeout (60 seconds) or Stop cancels pairing.
4. For an already paired host, replace steps 2–3 with 'R' followed by the viewer sending its 32-byte ticket over pinned TLS. Compare in constant time. Failure does not evict the paired viewer.
5. After successful authorization the host sends 'Y', the 32-byte ticket and a new random 32-byte touch grant. The viewer stores its ticket and acknowledges with `01`. Only then does the host start video. Losing the first acknowledgement leaves the host unpaired.
6. For touch the viewer sends the current grant after the encrypted 'T' request. The host checks it in constant time, replies 'Y' and checks the same active video lease again before processing each event. Reopening just touch reuses that grant. Reopening video replaces it. A video disconnect revokes it.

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
| 1 | pointer_id | u8, always 0 for the primary contact |
| 2 | norm_x | big-endian u16, 0 left through 65535 right |
| 4 | norm_y | big-endian u16, 0 top through 65535 bottom |

For example, `00 00 FF FF 00 00` presses the top-right pixel. The centered SurfaceView defines the video rectangle. Touches starting in the margins are ignored. Drags clamp to its edges. The sender tracks the original finger until lift or cancellation and may combine consecutive pending moves.

Windows maps each axis to the nearest pixel between the first and last pixels of the captured DXGI rectangle. It subtracts the virtual desktop origin and targets the pixel center in absolute SendInput coordinates. Down and up move the cursor and change the left button state. Cancel releases at the last location. A lost control or video session releases any held button. Reconnect starts with a fresh gesture and never replays queued touches.

The host enforces the touch switch even for authenticated sessions. Disabling touch releases a held button synchronously. Re-enabling requires a new down event.
