# Windows x64 USB tools and corresponding source

The local staging script retrieves MSYS2 UCRT64 packages, separate from the Google SDK distribution. See [SDK terms 3.4–3.5](https://developer.android.com/studio/terms), [AOSP ADB build](https://android.googlesource.com/platform/packages/modules/adb/+/refs/heads/main/Android.bp) and [MSYS2 build](https://packages.msys2.org/packages/mingw-w64-ucrt-x86_64-android-tools). The repository contains the build recipe, notices and checksums. No SDK executables or APKs are committed.

- ADB and Windows USB libraries are Android Open Source Project contributions, Apache 2.0. The [MSYS2 source package](https://repo.msys2.org/mingw/sources/mingw-w64-android-tools-37.0.0-2.src.tar.zst) has SHA-256 `9e3e89c52a53c93944a4c70071e84f3297f55012675ff1c50792bdabeba6cdb7`. This includes MSYS2's patches and build instructions.
- [android-tools 37.0.0](https://github.com/nmeum/android-tools/releases/tag/37.0.0) source archive SHA-256 `2725d09f892a3a38e534429f47a321f58ecf6a3169caa42c915fb2cb7d46be0e`.
- [MSYS2 adbwinapi 37.0.0](https://github.com/msys2/adbwinapi/releases/tag/37.0.0) sources SHA-256 `c2a57e05f47749cd4b3037ef1a0ececf6ac677e8eb3ec48fde7df20987964e69`, upstream ZIP SHA-256 `07f865968277469649353d3d073c55f695287d19ab67de357b1f15651e163655`. Both packaged DLLs have matching x64 PE section contents with different file headers.
- The adjacent adb.lock.json lists each package revision, license metadata, archive digest and individual file SHA-256. The runtime uses GCC libraries with the runtime exception, winpthreads, Brotli, LZ4, zlib, Zstandard, protobuf and Abseil. Package licenses are under licenses/ in the staged directory. Additional upstream notices including BoringSSL and libusb are under adb-notices/.
- Windows supplies the system and API set libraries. Keep the entire tools directory together. The LZ4 library uses the BSD 2-Clause license in adb-notices/lz4-LICENSE.txt. The LZ4 CLI is excluded.

## Rebuilding ADB with a modified libusb

ADB includes libusb 1.0.29 under the GNU Lesser General Public License version 2.1 or later. See adb-notices/libusb-NOTICE.txt. You may modify the library and relink ADB for your own use, including reverse engineering to debug those modifications. The Windows display applications run ADB as a separate executable.

The matching source archive is a companion download named `mingw-w64-android-tools-37.0.0-2.src.tar.zst` in the same release. Its SHA-256 is listed above. It includes the source tree, Windows USB API sources, build recipe, linker definitions and MSYS2 patches. Keep this archive available alongside binary downloads.

1. In a clean MSYS2 MSYS shell with base-devel and the UCRT64 toolchain, extract the archive with `tar -xf mingw-w64-android-tools-37.0.0-2.src.tar.zst` and enter `mingw-w64-android-tools`.
2. Inspect `PKGBUILD` and the patches, then run `MINGW_ARCH=ucrt64 makepkg-mingw -so` to install build dependencies, unpack and prepare the sources.
3. Edit `src/android-tools-37.0.0/vendor/libusb`. The recipe enables ANDROID_TOOLS_USE_BUNDLED_LIBUSB. The vendor CMake files define android_tools_libusb as a static library and link it into adb.
4. Run `MINGW_ARCH=ucrt64 makepkg-mingw -ef` from the recipe directory to use the prepared sources and relink. Extract the resulting UCRT64 package into a separate directory. Test its `ucrt64/bin/adb.exe` with the matching runtime dependencies in an isolated copy of the portable application. Modified files will differ from the published checksums.
