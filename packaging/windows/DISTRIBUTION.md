# Third-party distribution review • 16 December 2026

Internal test candidate only. The inventory below includes Windows build dependencies. Missing upstream notices and source obligations must be resolved before publishing.

- Cargo locks openh264 and openh264-sys2 0.9.10. The default source feature compiles OpenH264 2.7.0.2610 into the app. Its upstream license follows. The project compiles this module from source. Cisco excludes independently distributed builds from its own royalty coverage in the linked FAQ. Do not assume Cisco's patent coverage applies. Review applicable licensing obligations before distribution. https://www.openh264.org/faq.html
- MSYS2 UCRT64 android-tools 37.0.0-2 supplies ADB. See tools/adb/NOTICE.md, adb.lock.json, licenses and adb-notices in either ZIP. The lock records package and file hashes. Google SDK platform-tools binaries are excluded. The locked payload contains no standalone libusb DLL. This alone cannot establish linkage. Check the android-tools build recipe and actual static libusb linkage, corresponding sources and relinking materials before public redistribution.
- Extend uses the separately downloaded VirtualDrivers controller. The Windows app checks the pinned digest and SignPath signature. No driver is bundled or removed.
- Viewer 0.2.2 uses the existing Android release identity. For direct APK distribution verify developer identity, package ownership and applicable rollout regions before publishing. ADB development installs have a separate exemption. https://developer.android.com/developer-verification/guides/faq
- The viewer includes Kotlin runtime components under Apache 2.0. See https://github.com/JetBrains/kotlin/blob/master/license/LICENSE.txt and the accompanying ADB Apache license text.
