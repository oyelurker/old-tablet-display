# Old Tablet Display

Use a Windows x64 PC, a USB data cable and an Android tablet. The Windows candidate is unsigned. Check SHA256SUMS against a trusted copy before use. The installer runs for your account. Portable users should extract the entire ZIP to a writable folder.

1. Unlock the tablet. Enable USB debugging in Developer options, connect by USB and authorize only a computer you trust.
2. Start Old Tablet Display and choose the tablet. Select Install Viewer or Update Viewer, approve installation and select Open Viewer.
3. Choose Mirror to share your primary screen. For an independent screen, select Extend. Install the supported signed Virtual Display Driver separately when prompted. This first driver setup requires internet access and administrator approval. Mirror needs no virtual driver.
4. Select Start Display. Compare all eight digits and confirm on both screens only if they match. Reject unexpected requests.
5. Use Stop Display to end a session. Use Exit in the tray before upgrading. After a crash use Restore Previous Display Layout with the original monitors attached.

## Display and settings

The example screens use a generic tablet name.

![Display panel with Extend selected](guide/display.png)

![Settings panel with hardware encoding enabled](guide/settings.png)

![Viewer waiting for the PC on a Galaxy Tab A](guide/tablet.png)

## CLI

From the extracted CLI folder run `.\tools\adb\adb.exe install -r .\tools\viewer.apk`. Open the viewer on Android and run `.\old-tablet-display.exe --mirror` or `--extend`. Confirm matching codes on Android and type the digits in the terminal. Type `stop` before closing.

## Troubleshooting

- No tablet appears? Unlock it, check the USB data cable and authorize debugging. Close competing viewers.
- Pairing fails? Stop, update both apps and restart. A killed viewer process needs a fresh session.
- Setup reports busy files? Exit the app and wait for the bundled ADB server to exit or restart Windows before retrying. Do not remove another application's ADB installation.
- Removing the PC app leaves the Android viewer and shared driver installed. Remove those separately only if you no longer need them.
