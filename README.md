<p align="center">
  <img src="android/app/src/main/res/drawable-nodpi/display_mark.png" width="84" alt="">
</p>

<h1 align="center">Old Tablet Display</h1>

<p align="center">
  <strong>Turn an old Android tablet into a second Windows monitor over USB.</strong><br>
  Built for tablets with as little as 2 GB of RAM. Free and open source, always.
</p>

<p align="center">
  <a href="#try-the-beta"><img alt="Beta · local testing" src="https://img.shields.io/badge/Beta-local_testing-f58220?style=flat-square"></a>
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-1976d2?style=flat-square">
  <a href="#tested-devices"><img alt="Tested on Android 11" src="https://img.shields.io/badge/Android_11-tested-26834a?style=flat-square"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/License-MIT-565961?style=flat-square"></a>
</p>

<p align="center">
  <a href="#try-the-beta"><b>Try the beta</b></a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#tested-devices">Tested devices</a> ·
  <a href="#share-a-tablet-test">Share a tablet test</a>
</p>

<p align="center">
  <img src="docs/guide/display.png" width="820" alt="Windows app with a Galaxy Tab A connected over USB, Extend selected and touch enabled">
</p>

Put a lecture on the tablet and take notes on your laptop. Keep the docs beside your editor. Or drag a music player onto the tablet and tap to pause without leaving your work.

**Your PC runs the apps.** The tablet decodes the video and sends your taps and drags back over the same cable. That’s why a tablet that struggles with a browser full of tabs can still be useful on your desk.

## What you can do

| Mode | What you see on the tablet | What you need |
| --- | --- | --- |
| **Extend** | A separate Windows desktop. Drag a window across the edge of your monitor to move it onto the tablet. | The supported Virtual Display Driver. The Windows app guides you through setup. |
| **Mirror** | A copy of your main screen or another active display. Try this first to check picture quality and touch. | No extra display driver. |

- **Touch your desktop.** Tap to click or drag with one finger. Switch touch off for a view-only screen.
- **Tune it for older hardware.** Start with Balanced. Try Battery saver for a smaller video stream or High for sharper text.
- **Keep it local.** No account, subscription, root access or Wi-Fi required for streaming. The Windows package includes the Android viewer.
- **Pick up where you left off.** Reconnect the cable during an active session to resume. Stop Display restores the previous monitor layout after Extend.

## Tested devices

We started with one tablet. We’ll test more models as the beta grows, especially older devices with limited memory. [Add yours to the list](#share-a-tablet-test).

| Tablet | Test setup | What we verified |
| --- | --- | --- |
| **Samsung Galaxy Tab A** (SM-T515) | 2 GB RAM · Android 11 · USB · 1920 × 1200 | Video, touch, reconnect, sleep and wake, and a two-hour streaming session |

The Android viewer’s median memory use was **79.2 MiB** (PSS) during the [two-hour test](docs/verification/4g-memory.csv). The stream was capped at 30 fps. When the PC’s hardware encoder timed out, software encoding took over and the session continued. These [measurements](android/RELEASE.md#viewer-020-hardware-results-on-15-december-2026) are from viewer 0.2.0. We checked the redesigned waiting and pairing screens on the same tablet with 0.2.2.

**How much delay is there?** Our goal is to make moving a window feel as immediate as it does on your main display. We haven’t measured end-to-end latency yet. It depends on your PC’s encoder, the USB connection and the tablet’s video decoder.

## Try the beta

> [!IMPORTANT]
> **The beta is in local testing.** The Windows candidate is unsigned and a public installer is pending [release checks](docs/roadmap.md#4h). Check [GitHub Releases](https://github.com/oyelurker/old-tablet-display/releases) for published builds. You can [build from source](#build) today.

You’ll need a **Windows x64 PC**, an **Android tablet** and a **USB data cable**. A charging-only cable won’t work. The viewer targets Android 5.0 and newer. So far we’ve tested on Android 11.

## Quick start

If you have a trusted Windows test package, verify it against the supplied checksums, then install it or extract the entire portable ZIP.

1. **Connect the tablet.** Unlock it, enable **USB debugging** in Android Developer options and connect the cable. Authorize only a PC you trust.
2. **Install the viewer from Windows.** Select your tablet, click **Install Viewer** or **Update Viewer**, approve any Android prompt, then click **Open Viewer**. The tablet doesn’t need to download the APK from GitHub.
3. **Choose Mirror or Extend.** For Extend, follow **Install Virtual Display Driver** if prompted. First-time driver setup needs internet access and administrator approval. You can choose **Use Mirror Mode Instead**.
4. **Click Start Display.** Compare all eight digits and choose **Codes match** on both screens within one minute. Reject unexpected requests or mismatched codes.
5. **Try it out.** Drag a window by its title bar and tap a control on the tablet. When you’re done, click **Stop Display**. Closing the window can leave the session running in the tray.

<p align="center">
  <img src="docs/guide/tablet.png" width="640" alt="Android viewer waiting for the PC, with a Connection help button">
  <br><sub>The waiting screen on the Samsung Galaxy Tab A before you click Start Display.</sub>
</p>

<details>
<summary><b>Stuck during setup?</b></summary>

- **No tablet listed?** Unlock it, try another data cable and check for the Android authorization prompt. Open **USB help** on Windows or **Connection help** on the tablet.
- **Asked to pair again?** Each new Start Display session requires approval on both screens. A brief cable disconnect can resume without pairing if both apps keep the session alive.
- **Layout changed after a crash?** Reconnect the original monitors and choose **Restore Previous Display Layout** on startup or **Restore Displays** from the tray.

See the [setup and recovery guide](docs/development.md#windows-desktop-preview) for driver setup, migration and diagnostics.

</details>

## Share a tablet test

**Have an old tablet in a drawer?** [Send a tablet report](https://github.com/oyelurker/old-tablet-display/issues/new?template=tablet-test.md) even if you never got a picture. A model number and the step where you got stuck can help the next person with that device.

Include your tablet model, RAM, Android version, Windows version and quality preset. Tell us how moving a window felt and whether unplugging and reconnecting worked. Leave out device serial numbers, pairing codes and private screen contents.

You can also [contribute code or docs](CONTRIBUTING.md), [follow the roadmap](docs/roadmap.md) or [report a security issue privately](SECURITY.md).

## Build

For a first test from source, follow the [Windows host and Android debug build](docs/development.md#build), then run the [USB smoke test](docs/development.md#usb-smoke-test). This route uses the command line and doesn’t require the project’s signing key.

The [Windows desktop build](docs/development.md#windows-desktop-preview) bundles a [specific signed APK](desktop/viewer.lock.json). See [Android releases](android/RELEASE.md), [Windows packaging](packaging/windows/README.md) and the [USB protocol](docs/protocol.md) for details.

## License

Old Tablet Display is free and open source under the [MIT License](LICENSE). [Bundled components](desktop/ADB-NOTICE.md) have their own licenses.
