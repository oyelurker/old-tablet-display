# Beta 1 local verification

16 December 2026 · Windows x64 · Samsung Galaxy Tab A SM-T515 · Android 11 · signed viewer 0.2.2

The initial Windows binaries below were built from commit `3761ecd`. See the distribution rebuild section for changes since then. The hardware runs used the extracted CLI ZIP and its USB tools. The tablet already had viewer 0.2.2 installed.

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

## Distribution rebuild

The original local ZIPs included a self-compiled OpenH264 library. [Cisco's FAQ](https://www.openh264.org/faq.html) distinguishes source builds from its own distributed module. Commit `bb58fdb` removes OpenH264 from both Cargo locks and uses the [Windows H.264 encoder](https://learn.microsoft.com/en-us/windows/win32/medfound/h-264-video-encoder) for software encoding. The app now requires Media Foundation even when hardware encoding is disabled.

- Verified software framing, decoder recovery and a forced software Extend session at 1920 × 1200. The SM-T515 showed the test pattern, delivered the expected drag and recovered from a targeted ADB transport reset. The original monitor layout stayed intact. This short test does not repeat the two-hour hardware-to-software transition.
- Inspected the SHA-256 pinned MSYS2 android-tools 37.0.0-2 source recipe and vendor CMake definitions. They enable bundled libusb, define a static target and link it to ADB. The release now includes the matching source archive, patches, build recipe, Windows API sources, [relinking instructions](../../desktop/ADB-NOTICE.md) and LGPL text. See [LGPL 2.1 section 6](https://www.gnu.org/licenses/old-licenses/lgpl-2.1.en.html#section6). Keep these downloads together. A fresh MSYS2 rebuild has not been run.
- The MSYS2 LZ4 package contained a licensing overview. Added the library's BSD notice from `lz4-1.11.1/lib/LICENSE` inside the source tarball with SHA-256 `683fed08a844ad012196381e40badf80c0bbe4962959761416d41c9e67d77ec7`.
- Prepared the beta as unsigned on Windows with an explicit publisher warning. The signed Android package is unchanged. Review [Android's developer verification FAQ](https://developer.android.com/developer-verification/guides/faq) for the intended regions and installation route. ADB testing does not establish eligibility for direct APK distribution.

### Final local package verification

- Rebuilt with the path remapping script at `8ea364e`. Both Windows executables passed the local profile check. Three offline tests cover path detection, acceptable remapped paths and rejection of a substituted source archive.
- Verified 92 files in each ZIP and all eight checksums, including the MSYS2 source archive. APK signatures v1, v2 and v3 matched the pinned certificate. Windows setup reported NotSigned as expected.
- The isolated rc.1 upgrade fixture preserved the prior build when a simulated open event caused silent cancellation. A subsequent upgrade installed the expected executable and viewer. Uninstall preserved the unrelated test file. This check does not exercise a live user approving shutdown.
- All 41 Rust tests passed across the default and opt-in runs. Device checks used the same encoder code before path remapping. No clean-machine or hosted CI result is claimed.

## Before publication

- Follow [Windows installer QA](../../packaging/windows/README.md#installer-qa) on a clean PC with a first-time tester. Include active upgrade approval and cancellation, settings removal, offline use, a disconnected virtual output and forced termination recovery.
- Confirm the Android distribution route and review the final [third-party notices](../../packaging/windows/DISTRIBUTION.md) and source delivery together.
- Run the hosted workflow with the approved signed viewer URL and inspect the resulting checksums. Only publish assets from the approved build. Keep the Android signing identity private.

No GitHub release or tag was created by this verification.
