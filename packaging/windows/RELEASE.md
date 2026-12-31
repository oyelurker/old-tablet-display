# Old Tablet Display 1.0.0-beta.2

This Windows x64 beta fixes automatic display selection and full-screen sizing in Extend. If your tablet already runs Android viewer 0.2.2, keep using it.

## Install or update

Download **old-tablet-display-1.0.0-beta.2-setup.exe** for a fresh installation. To upgrade, stop the current session and exit Old Tablet Display from the system tray before running setup. The installer includes the signed Android viewer and the USB tools. Windows executables are unsigned and Windows may show an unknown publisher warning. SHA256SUMS lists the release file hashes.

For a portable installation, extract the entire portable ZIP. The CLI ZIP is for terminal users. The source archive and THIRD-PARTY.txt accompany the bundled USB tools.

Viewer 0.2.2 uses signing certificate SHA-256 `e4f0ba7460e19308bc12c25f391c4792a4ae8d21b68fef6a779c12913afb6b4d`.

## Using Extend

1. Connect the tablet over USB and open the viewer.
2. Select **Extend** on the PC and click **Start Display**. First-time Extend setup requires the supported Virtual Display Driver with one virtual output.
3. Confirm the matching pairing code on both screens.

Extend now recognizes a virtual monitor even when Windows reports its display path under the laptop GPU. It can separate a duplicated laptop and virtual monitor into two desktops.

Extend prefers a Windows display mode matching the tablet. If the driver offers only a different aspect ratio, the standard quality presets scale the entire desktop to fill the tablet. That fallback can stretch the picture slightly. A native tablet resolution preserves its proportions. Custom stream dimensions still take precedence.
