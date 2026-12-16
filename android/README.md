# Unify Android Wallet (WIP)

This is the starting point for an Android build of the Unify wallet, based on the Qt6/QML prototype (`src/qt/bitcoin_qml.cpp` + `qml/`).

## Status

- Scaffold only: Android manifest + CMake skeleton + mobile-responsive QML tweaks.
- Not yet built/tested on Android in this repo session (Android SDK/NDK + Qt for Android not installed on this machine).

## What exists

- `android/AndroidManifest.xml` - Qt Android app manifest (package `org.unify.wallet`, lib `unify-qt-android`).
- `cpp-source/CMakeLists-android-qml.txt` - CMake scaffold for Android/desktop QML build.
- `cpp-source/src/qt/bitcoin_qml.cpp` - QML entrypoint (shared core with desktop).
- `cpp-source/src/qt/qml/Main.qml` - QML UI (now has basic compact/mobile layout switch at width < 760).

## Prerequisites (to build)

1. Android SDK + NDK (r26+ recommended).
2. Qt 6.x for Android (arm64-v8a; optionally armeabi-v7a/x86_64) matching host Qt tools.
3. Cross-compiled deps for Android:
   - OpenSSL
   - Boost (system/filesystem/thread/program_options/chrono)
   - Berkeley DB (BDB 4.8/5.3 compatible, same wallet format)
   - miniupnpc (optional)
   - LevelDB (build for Android target; current CMake expects `src/leveldb/libleveldb.a`/`libmemenv.a` or needs adjustment)

## Build sketch (arm64)

```bash
export ANDROID_SDK_ROOT=$HOME/Android/Sdk
export ANDROID_NDK=$ANDROID_SDK_ROOT/ndk/<version>
export QT_ANDROID=$HOME/Qt/6.x.x/android_arm64_v8a

cmake -S cpp-source -B build-android-arm64 \
  -DCMAKE_TOOLCHAIN_FILE=$ANDROID_NDK/build/cmake/android.toolchain.cmake \
  -DANDROID_ABI=arm64-v8a \
  -DANDROID_PLATFORM=android-26 \
  -DCMAKE_PREFIX_PATH=$QT_ANDROID \
  -DBDB_INCLUDE_DIR=/path/to/bdb/include \
  -DBDB_LIBRARY=/path/to/bdb/libdb_cxx.a \
  -DOPENSSL_ROOT_DIR=/path/to/openssl-android \
  -DBOOST_ROOT=/path/to/boost-android

cmake --build build-android-arm64 -j$(nproc)
```

Then package with `androiddeployqt` (Qt Android tooling) using the generated deployment settings.

## Known work needed

- Build/provide Android deps (BDB/Boost/OpenSSL/LevelDB) - biggest blocker.
- Replace prebuilt LevelDB archive path with target-built LevelDB.
- Remove/guard x86 SSE2 (`scrypt-sse2.cpp`) for ARM (CMake scaffold already does this).
- Android storage/permissions: use app-private storage for datadir; handle runtime permissions as needed.
- Background/sync behavior: full node on mobile needs careful battery/network handling (or move to light/SPV mode later).
- QML mobile UX polish: touch targets, keyboard-safe send form, no desktop-only dialogs, safe-area insets.
- Wallet backup/export UX for Android (SAF/share).
- Notifications/service lifecycle for sync/staking.
- Test on real device/emulator.

## Notes

- Core consensus/wallet code is shared with desktop wallet (same chain/wallet format). Back up `wallet.dat` before testing.
- Do not copy wallet keys to untrusted machines.
