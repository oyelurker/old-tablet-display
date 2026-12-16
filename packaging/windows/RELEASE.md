# Old Tablet Display 1.0.0-beta.1

Local evaluation build for Windows x64. All Windows application and installer executables are unsigned. Viewer 0.2.2 is signed with certificate SHA-256 `e4f0ba7460e19308bc12c25f391c4792a4ae8d21b68fef6a779c12913afb6b4d`. Check the exact files against SHA256SUMS.

## Which file should I use?

- Choose the **setup.exe** for a per-user installation or extract the entire **portable.zip** to run without installation. Both include USB tools and the signed Android app.
- The **cli.zip** is for terminal users. The separate **viewer-0.2.2.apk** is optional.
- Start with Mirror. Extend needs the separately installed Virtual Display Driver. Compare the eight digits on both devices before approving. Use only a trusted PC for USB debugging.

## What to test

This candidate includes paired USB video and touch, app-local ADB, the Android viewer, automatic Extend setup and recovery, and per-user Windows setup. See QUICKSTART.md inside the archives.

Tested streaming on Samsung SM-T515 with Android 11 at 1920×1200. Android 5.0 is the minimum API target and remains untested on hardware. Hardware encoding can switch to software. No independent pairing security audit has been performed. Clean-machine validation, licensing review and distribution approval remain open.
