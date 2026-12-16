# Beta 1 local verification

16 December 2026 · Windows x64 · Samsung Galaxy Tab A SM-T515 · Android 11 · signed viewer 0.2.2

The tested Windows binaries were built from commit `3761ecd`. The hardware runs used the extracted CLI ZIP and its USB tools. The tablet already had viewer 0.2.2 installed.

## Results

| Check | Observed result |
| --- | --- |
| Rust | Formatting and locked release builds passed in both crates. 28 host and 8 desktop tests passed by default. All five opt-in host tests passed separately, including 20 restarts and decoder recovery. |
| Package integrity | 91 files verified per ZIP. All seven entries in SHA256SUMS matched. The APK passed v1, v2 and v3 signature checks with the pinned certificate. |
| Mirror | Primary 1920 × 1080 at 125% scaling. A test pattern appeared on the tablet and the Windows test window received the drag from (880, 540) to (1040, 540). |
| Extend | Selected the existing 1920 × 1200 virtual screen at 150% scaling. Drag received from (880, 600) to (1040, 600). Both modes used Media Foundation at a 10 Mbps target and 30 fps cap. |
| Pairing and reconnect | Compared eight digits before approving on both ends. During an ADB transport reset the host briefly reported a mapping failure. Video and touch reconnected without another prompt. The test did not physically unplug USB. |
| Stop | Both displays retained their original positions, sizes, primary designation and scaling. No reverse mappings or pending layout remained. The virtual screen was already active, so this run did not exercise a topology change or crash restore. |
| Early Stop | A preliminary stop during setup left a mapping behind. The fix lets an in-flight mapping command report success before cleanup. Three stops at the pairing prompt left no mappings. A unit test covers interruption between the two port creations. |
| Installer | Isolated rc.1 test installation upgraded to beta.1. The installed desktop executable and viewer matched the new hashes. Uninstall removed the owned files and shortcuts and preserved the unrelated sentinel. |

## Before publication

- Follow [Windows installer QA](../../packaging/windows/README.md#installer-qa) on a clean PC with a first-time tester. Include active upgrade approval and cancellation, settings removal, offline use, a disconnected virtual output and forced termination recovery.
- Resolve the [distribution review](../../packaging/windows/DISTRIBUTION.md), decide Windows signing and confirm the Android distribution route. The Windows binaries are unsigned.
- Run the hosted workflow with the approved signed viewer URL and inspect the resulting checksums. Only publish assets from the approved build. Keep the Android signing identity private.

No GitHub release or tag was created by this verification.
