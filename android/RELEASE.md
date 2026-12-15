# Android viewer 0.2.2

This release is for trusted local USB testing. The viewer requests landscape in both directions. Portrait remains experimental. Requires a Phase 4G host and [pairing](../docs/protocol.md) on both screens. Release 0.1.4 upgrades in place.

| Field | Value |
| --- | --- |
| Package | `org.oldtabletdisplay.viewer` |
| Version code | 8 |
| Minimum / target Android API | 21 / 36 |
| APK SHA-256 | `1d4ac5a4a23242d9f27940792a58bf72a5e94b722e4cdac08572d6ab8d4d1657` |
| Signing certificate SHA-256 | `e4f0ba7460e19308bc12c25f391c4792a4ae8d21b68fef6a779c12913afb6b4d` |
| Signatures | v1, v2 and v3 |
| Shrinking | Disabled in this release |

## One-time migration

Open **Old Tablet Display** on Windows. If **Update Viewer** reports a signature mismatch and the tablet runs the old project debug build, uninstall **Old Tablet Display** once from Android Settings. This deletes that app's data. On Windows, refresh, choose **Install Viewer**, confirm the tablet and choose **Open Viewer**. Leave unrelated apps alone. Future updates use the same release certificate and install in place. If the installed app already has a release signature, investigate the signer before uninstalling anything.

The desktop installer targets only the package in the table. Developer builds use `.debug` and design previews use `.preview`. Do not run multiple viewers against one stream.

## Build and verify

Use a PowerShell session with JDK 17 in `JAVA_HOME`, the Android SDK in `ANDROID_HOME`, platform 36 and Build Tools 35.0.0. These commands run from the repository root. The signing script expects an existing release identity on the signing PC.

```powershell
.\android\gradlew.bat -p android :app:assembleRelease
.\android\sign-viewer.ps1
$apk = "android\app\build\outputs\apk\release\viewer.apk"
& "$env:ANDROID_HOME\build-tools\35.0.0\apksigner.bat" verify --verbose --print-certs $apk
Get-FileHash -Algorithm SHA256 $apk
python desktop/stage.py
```

The Gradle output is unsigned. The script uses [apksigner](https://developer.android.com/tools/apksigner) on the unsigned APK and checks the signer before replacing `viewer.apk`. No signing password is passed to Gradle. The signing directory defaults to `%LOCALAPPDATA%\old-tablet-display\signing` and contains `viewer.p12` (alias `viewer`) and `password.dpapi` protected for the signing Windows account. Keep both out of Git. Keep an independent, protected recovery copy of the key and its password off the PC. Copying only a DPAPI file to another account is insufficient. Never regenerate the key for an update. See [Android signing and updates](https://developer.android.com/studio/publish/app-signing).

Staging pins the exact tested APK, including its build metadata. To reuse it on another PC, run `python desktop/stage.py --viewer PATH_TO_SIGNED_APK`. A different build can have a different digest even at the same source version. For a new release, increment the Gradle version code and name, build and check the signer, verify an upgrade on hardware, and update [the viewer lock](../desktop/viewer.lock.json), the version threshold in `desktop/src/control.rs`, the install text in `desktop/src/view.rs` and this record together. A hash mismatch stops staging before the existing viewer is replaced.

## Device checks

Connect one authorized tablet and start a fresh 16:10 host session. Close the signed viewer first. Approve matching codes on both devices during the first minute of instrumentation. The following test uses a separate debug package. It requests portrait and landscape only in that activity. It checks the surface rectangle, the hidden waiting view and touch routing on both sides of the letterbox boundary. It intercepts test touches locally.

```powershell
.\android\gradlew.bat -p android :app:assembleDebug :app:assembleDebugAndroidTest :app:lintDebug
adb install -r android/app/build/outputs/apk/debug/app-debug.apk
adb install -r android/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
adb shell am instrument -w org.oldtabletdisplay.viewer.debug.test/org.oldtabletdisplay.viewer.ViewerChecks
```

Look for `PASS`. Stop Display, reopen the signed viewer and start a new session. For release verification, check cold start, background/resume, ten USB reconnects, corner taps and a drag, and take 30 minutes of `adb shell dumpsys meminfo org.oldtabletdisplay.viewer` samples. Record the device, video settings and any differences from the baseline.

### Signed viewer decoder recovery

Stop the regular host and open the release viewer. With a single authorized tablet and port 7000 free, run the following from the repo root. Compare codes on both screens and enter the matching digits in the test terminal. The test uses synthetic video and never opens touch or captures the desktop.

```powershell
adb reverse --no-rebind tcp:7000 tcp:7000
if ($LASTEXITCODE) { throw "Use a free reverse mapping" }
try {
    $env:OTD_VIEWER_CHECK = "1"
    cargo test --manifest-path host/Cargo.toml --locked --lib viewer_decoder_recovery -- --ignored --nocapture
} finally {
    Remove-Item Env:OTD_VIEWER_CHECK
    adb reverse --remove tcp:7000
}
```

Check the viewer log for two rendered configurations (640×400 then 640×480), a rejected configuration with a missing PPS and another rendered 640×400 picture. The test host keeps the original socket open during the fault and waits for an authenticated retry. A passing host assertion confirms the reconnect. Check the final rendered frame separately.

## Viewer 0.2.2

The waiting and pairing screens use the Windows artwork and pre-rendered glass reflections. Check Connection help, compare all eight digits including leading zeros, and verify both Reject and Codes match on a new pairing. The USB transport and pairing protocol are unchanged.

## Viewer 0.2.1

Phase 4I refreshes the launcher, adaptive icon, themed icon and waiting screen mark. The signing certificate and pairing protocol are unchanged. The earlier hardware measurements apply to 0.2.0.

## Viewer 0.2.0 hardware results on 15 December 2026

Samsung SM-T515 running Android 11, connected by USB to Windows in Extend mode. The host rejected release 0.1.4. The signed update from code 5 to 6 succeeded without uninstalling. The installed 0.2.0 APK matched SHA-256 `b04af3b12ce18c073436c6bad3baa0446ba5df378a93294d21a01b06dd31a2c0` and the signer in the table.

- Backgrounding during pairing interrupted the exchange. A new prompt appeared on resume. After comparing the codes and confirming both ends, Home and reopen restored video and touch without another prompt.
- The [two-hour run](../docs/verification/4g-memory.csv) used a moving test pattern at 1920×1200, 10 Mbps target and 30 fps cap. All 121 samples had one activity and four viewer workers. Viewer PSS started at 79.1 MiB, peaked at 83.7 MiB and finished at 78.0 MiB. Median PSS was 79.2 MiB. The host working set ranged from 97.6 to 109.0 MiB.
- Media Foundation timed out shortly after one hour. OpenH264 took over, Android rendered the new configuration and the same authenticated session continued. The test surface received a drag from (580,620) through release at (1340,620) at both ends of the run. Stop returned 0 with no reverse mappings or pending layout. A cancelled ADB poll reported a spurious warning on Stop. The follow-up build suppresses that warning when cancellation is in progress. With this build, a targeted ADB transport restart recovered video and touch without re-pairing. Stop exited cleanly with both listeners closed and no warning.
- The synthetic decoder check rendered both resolutions, rejected the incomplete configuration and rendered a third picture after authenticated reconnect. This tests decoder setup failure, not a device codec crash.
- The Windows TLS 1.2 test peer exercised the older protocol path. Android API 21 hardware remains untested. Debug lint reported zero errors and nine warnings, including the deliberate private trust manager described in the [protocol](../docs/protocol.md), two button styling warnings and the six prior checks. Independent review of the pairing design remains advisable before distribution.

## Viewer 0.1.4 hardware results on 14 December 2026

Samsung SM-T515, Android 11 (API 30), 2 GB class, USB and Windows Media Foundation at 1920x1200, 10 Mbps target and 30 fps cap. The Windows desktop app kept its existing Extend session throughout the tests.

- Verified the old debug certificate, saved its APK and removed the original debug installation with consent. Installed release code 3. The Windows host's bundled ADB installer upgraded 3 to 4 and 4 to 5 and opened the viewer. The first installation timestamp stayed unchanged. The installed code 5 APK matched SHA-256 `f0b133695e9181cf00dc15d0ae142d3021a576225c701d8346c35b2ed55e4a00`. Staging rejected the older signed APK.
- Android reported a 728 ms cold activity start. With animations enabled, the log recorded 190 ms from the first-frame callback to the hidden overlay (150 ms requested transition). With the tablet's normal animation scale of zero, the overlay disappeared immediately. The original scale was restored.
- Code 4 stacked activities on repeated launches. Code 5 uses one activity and a serialized receiver with an idle timeout. Three Home/resume cycles left zero video and touch workers after five seconds in the background, then one receiver, one decoder output thread, one touch sender and one touch EOF listener after resume.
- Ten targeted ADB transport reconnects over USB recovered in 1.67 to 4.68 seconds, median 2.76 s, from the viewer logging disconnect to video visible. This exercises software transport resets. Physical cable removal and reauthorization remain separate checks.
- A temporary Windows test surface on the virtual output received all four automated taps at the expected combinations of x=48/1871 and y=48/1151. A drag from (580,620) to (1340,620) arrived with both endpoints and release.
- The isolated debug instrumentation test passed landscape, portrait and landscape again. Portrait displayed a centered 1200x750 surface at (0,585) inside 1200x1920. Both letterbox margins rejected test touches and both video edges accepted them. The release continues to request landscape.
- [Thirty-minute memory run](../docs/verification/4f-memory.csv) with 61 samples at 30-second intervals. Median PSS was 75.2 MiB and maximum 76.0 MiB. Every sample had one activity and four viewer workers with the same process in the foreground. The same tablet's preview measured about 89 MiB before migration. The comparison is indicative because the workloads were live desktop sessions. No extra frame copy was added to the video path.
- Release lint and the debug test build passed. Debug lint reported six warnings covering view inflation, Gradle, fixed orientation, adaptive icon and two touch accessibility checks. A separate R8 build succeeded, but only the unshrunk signed release went through the full device run.
