# Build a Windows candidate

Use the [root build instructions](../../README.md#build) and Windows x64. Tested with Rust 1.100.1 MSVC, Python 3.12, JDK 17, Gradle 8.13 via the checked-in wrapper, SDK platform 36 and Build Tools 35.0.0. Windows tar.exe must extract Zstandard and 7z. The project downloads the SHA-256 pinned electron-builder NSIS 3.0.4.1 compiler into desktop/target. Build in a trusted checkout.

## Local packaging

Use a trusted copy of viewer 0.2.2 matching [the lock](../../desktop/viewer.lock.json). The package script also accepts the default local signed release from [Android signing](../../android/RELEASE.md). Do not change the lock for an unverified APK. Use PowerShell 7 at the repo root.

```powershell
foreach ($project in 'host','desktop') {
    $m = "$project/Cargo.toml"
    cargo fmt --manifest-path $m --check && cargo test --locked --manifest-path $m
    if ($LASTEXITCODE) { exit 1 }
}
./packaging/windows/build.ps1
python packaging/windows/package.py --viewer PATH_TO_SIGNED_APK
python packaging/windows/verify.py
```

Use the release script for the last build before packaging. It remaps local profile, checkout and Cargo source paths in both executables. A normal Cargo rebuild may put local paths back.

Find the files in `desktop/target/dist/1.0.0-beta.1`. Keep SHA256SUMS with the candidate. Publish the pinned MSYS2 source archive from this directory alongside every binary release. It provides the ADB and libusb sources and build scripts described in [the USB notices](../../desktop/ADB-NOTICE.md). verify.py checks the exact inventory and digests against both built executables, notices, viewer and each ADB dependency. Checksums alone do not authenticate the publisher.

## Installer QA

```powershell
python packaging/windows/package.py --test --previous-test
python packaging/windows/package.py --test
./packaging/windows/smoke.ps1
```

With the archived isolated rc.1 fixture available, run `./packaging/windows/smoke.ps1 -PreviousVersion 1.0.0-rc.1` to upgrade an actual older payload. The check compares the upgraded desktop executable and viewer with the current build and viewer lock.

Run without another session or recovery marker. Both test installers use an isolated identity under LOCALAPPDATA/Programs, HKCU and the current user's shortcuts. The first fixture uses the same payload under an older version label. The test simulates the running-app event to verify silent cancellation before checking replacement and preservation of unrelated files. It does not represent a prior shipped version. The normal installer asks before requesting graceful Exit via a per-session Windows event. It refuses to proceed if the app remains open, a layout is pending or a bundled file cannot be opened for writing. It does not kill ADB servers. File removal uses a generated allowlist. Revisit obsolete files explicitly when changing the payload across releases.

Before publishing, use a clean x64 Windows account and a first-time tester. Follow [Quick start](QUICKSTART.md) with no development tools on PATH. Test offline Mirror, install the driver separately, then repeat offline in Extend. Disconnect USB and reconnect, toggle touch during a drag, exit from the tray and verify original monitors and USB mappings. Test upgrading an active prior candidate with approval and cancellation. Test uninstall with settings preserved and removed. Check unrelated ADB installations and shared drivers. Record Windows build, tablet model, OS versions, result and outstanding issues.

## CI and release gate

The read-only workflow runs on version tags or manual dispatch. Set repository variable OTD_VIEWER_URL to a trusted HTTPS location serving the exact pre-signed APK. CI separately compiles unsigned Android sources. It checks the external APK digest and certificate before packaging. The signing identity stays on the signing PC. Never upload the keystore, DPAPI password or signing folder. CI uploads build artifacts only. It does not create a release.

No Windows signing certificate was available for this candidate. Before a signed build, sign the host and desktop binaries with the approved Windows identity, verify Authenticode, then build and sign the installer and regenerate checksums after the last signature. Update release status and verify the final signer on another machine. Review [distribution gates](DISTRIBUTION.md), the embedded uninstaller signing plan and the pairing design before public release.
