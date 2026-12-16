# Old Tablet Display 1.0.0-beta.1

Local evaluation build for Windows x64. All Windows application and installer executables are unsigned. Viewer 0.2.2 is signed with certificate SHA-256 `e4f0ba7460e19308bc12c25f391c4792a4ae8d21b68fef6a779c12913afb6b4d`. Windows may warn about an unknown publisher. Verify the download source and compare hashes with a trusted copy of SHA256SUMS. A matching checksum alone does not identify the publisher.

## Which file should I use?

- Choose the **setup.exe** for a per-user installation or extract the entire **portable.zip** to run without installation. Both include USB tools and the signed Android app.
- The **cli.zip** is for terminal users. The separate **viewer-0.2.2.apk** is optional.
- Start with Mirror. Extend needs the separately installed Virtual Display Driver. Compare the eight digits on both devices before approving. Use only a trusted PC for USB debugging.
- The **.src.tar.zst** archive provides the corresponding ADB and libusb source for developers. Rebuild instructions are included in THIRD-PARTY.txt.
- Both video paths require Windows Media Foundation. On Windows N editions, install the Media Feature Pack if it is missing.

## What to test

This candidate includes paired USB video and touch, app-local ADB, the Android viewer, automatic Extend setup and recovery, and per-user Windows setup. See QUICKSTART.md inside the archives.

Tested streaming on Samsung SM-T515 with Android 11 at 1920×1200. Android 5.0 is the minimum API target and remains untested on hardware. Hardware encoding can switch to software. No independent pairing security audit has been performed. Clean-machine validation and distribution approval remain open.
