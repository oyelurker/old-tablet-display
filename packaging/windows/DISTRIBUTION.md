# Old Tablet Display third-party notices

The project code is MIT licensed. Third-party components retain their respective licenses. The inventory below also includes Rust build dependencies for Windows x64.

- Windows provides the Media Foundation H.264 encoders. The host and desktop builds do not ship an OpenH264 implementation. The Android viewer uses the device's MediaCodec.
- The MSYS2 UCRT64 android-tools 37.0.0-2 build includes libusb 1.0.29. The matching source archive and rebuilding instructions are described below. The USB tools directory contains the package inventory, individual hashes and additional licenses. Google SDK platform-tools binaries are excluded.
- The Android viewer includes the Kotlin standard library from JetBrains under Apache 2.0. The Apache license text follows in the Android notices. See https://github.com/JetBrains/kotlin/blob/master/license/LICENSE.txt
- Extend uses a separately downloaded Virtual Driver Control installer from https://github.com/VirtualDrivers/Virtual-Display-Driver/releases. The app checks its pinned digest and signature before opening setup. Neither the controller nor its driver is included in these packages.
