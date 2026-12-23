# Unify Wallet

<p align="center">
  <img src="unify-logo.png" width="128" alt="Unify logo">
</p>

The original **Unify** cryptocurrency wallet (`v1.3.0.5-g-POS`, proof-of-stake),
modernized and kept compatible: same chain, same wallet format, same keys, same
databases. Built on the original C++ core (with added SPV-lite support for Lite builds).

This repo now includes:

- **Full desktop wallet** (Qt Widgets) — Linux AppImage + Windows installer/zip
- **Lite SPV wallet** (no full chain download, no staking) — Android APK (Kotlin/Compose), Linux AppImage/tarball, Windows installer/zip (Qt6/QML)

## New-genesis UNIFY (WIP, Rust-first desktop)

This branch also contains the new **UNIFY own-genesis** chain work (separate from the old Unify chain):

- Rust desktop wallet GUI: `rust-testing/` (`unify-gui`, egui/eframe)
- C++ node/daemon used as current network backend (PoW bootstrap then PoS)
- Chain params: [`rust-testing/CHAIN-PARAMS.md`](rust-testing/CHAIN-PARAMS.md)
- Old-UNIFY claim process: [`rust-testing/CLAIM-OLD-UNIFY.md`](rust-testing/CLAIM-OLD-UNIFY.md)

### Run (dev)

Node (C++ backend, built from `unirust` fork source):
```bash
./unifyd -datadir=<datadir> -conf=<datadir>/unify.conf
```

Rust GUI:
```bash
cd rust-testing
cargo run --bin unify-gui
```

Default GUI RPC target is `127.0.0.1:28455` (editable in Network tab). Mainnet P2P is `28444` / RPC `28445` (see chain params).

![Modern Qt wallet on the Overview page](screenshots/qt-loaded.png)

## Downloads

Get builds from the [Releases page](https://github.com/zastils/unify-wallet/releases).

| Platform | Full wallet | Lite wallet (SPV) |
|---|---|---|
| Android | — | `unify-wallet-android.apk` |
| Windows | `UnifyWallet-Setup-Windows-x86_64.exe` / `.zip` | `UnifyWallet-Lite-Setup-Windows-x86_64.exe` / `.zip` |
| Linux | `UnifyQtWallet-x86_64.AppImage` | `UnifyWallet-Lite-x86_64.AppImage` / `.tar.gz` |

### Android (Lite / SPV)
1. Download `unify-wallet-android.apk` from the [Android release](https://github.com/zastils/unify-wallet/releases/tag/v1.3.0.5-android-spv.1).
2. Install it (allow unknown apps if prompted).
3. Optional fast sync: download `unify-spv-bootstrap.tar.gz` from the same release, place it in your phone **Download** folder, then use **Import bootstrap** in the app (Network page).

### Linux (Full wallet AppImage)
1. Download **`UnifyQtWallet-x86_64.AppImage`** from the [Linux release](https://github.com/zastils/unify-wallet/releases/tag/v1.3.0.5-modern).
2. Make it executable and run it:

   ```bash
   chmod +x UnifyQtWallet-x86_64.AppImage
   ./UnifyQtWallet-x86_64.AppImage                      # data in ~/.unifyV2
   ./UnifyQtWallet-x86_64.AppImage -datadir=/path/to/data   # existing wallet
   ```

### Linux (Lite / SPV)
Download `UnifyWallet-Lite-x86_64.AppImage` (or the `.tar.gz`) from the [Linux release](https://github.com/zastils/unify-wallet/releases/tag/v1.3.0.5-modern).

```bash
chmod +x UnifyWallet-Lite-x86_64.AppImage
./UnifyWallet-Lite-x86_64.AppImage
```

> **Existing wallet from the container build?** The old Docker launcher
> created `data/` as root. Before opening that same datadir with the
> AppImage (which runs as your user), fix ownership once:
> `sudo chown -R $USER:$USER /path/to/data`

![AppImage running natively on the host](screenshots/appimage-screenshot.png)

## Network bootstrap

The Unify P2P network has been offline since 2021: every seed in the original
source is dead. This build adds a live bootstrap peer at the top of
`strMainNetDNSSeed` (`cpp-source/src/net.cpp`):

```c
{"62.83.182.165", "62.83.182.165"},   // live relay (Netcup Nuremberg, Dec 2026)
```

Seed entries may be raw IPs, and the seed port is always the default `18649`,
so the wallet dials `62.83.182.165:18649` on startup. The relay forwards that
port over WireGuard to a wallet behind CGNAT, so the actual peer is a home
machine, not the VPS.

**Older wallet builds** (or a running instance) can join with:

```bash
./UnifyQtWallet-x86_64.AppImage -addnode=62.83.182.165
```

or in `unify.conf`:

```ini
addnode=62.83.182.165
```

If you run a **public** node behind a relay, also set `externalip=<public ip>`
in `unify.conf` so peers are told the address they can actually reach, and set
`bantime=0` when several peers share one source address after NAT.

Verified end to end: a fresh datadir synced through `62.83.182.165:18649` to
height 15000, and the relay answers from CA, DE, PT, RU, TR and US.

## Windows

Download from the [Windows release](https://github.com/zastils/unify-wallet/releases/tag/v1.3.0.5-win64):

- **Full wallet:** `UnifyWallet-Setup-Windows-x86_64.exe` (installer) or `UnifyWallet-Windows-x86_64.zip` (portable)
- **Lite SPV wallet:** `UnifyWallet-Lite-Setup-Windows-x86_64.exe` (installer) or `UnifyWallet-Lite-Windows-x86_64.zip` (portable)

The full wallet bundle contains `unify-qt.exe` + Qt6/MinGW runtime DLLs, the
`platforms/qwindows.dll` plugin, and OpenSSL's `ossl-modules/legacy.dll`
(RIPEMD160) — no other installs needed. Default datadir is
`%APPDATA%\Unify\`; pass `-datadir=C:\path\to\data` for an existing wallet.
The installers are **unsigned** (no code-signing certificate yet), so Windows
SmartScreen may warn on first run.
See [`README-WINDOWS.md`](README-WINDOWS.md) for build details and the
Berkeley DB note (Windows bundles BDB 18.1.40; **back up your datadir
before first opening it with a new build**).

![Windows wallet running under Wine](screenshots/windows-screenshot.png)
| `unify-qt-modern` | Same wallet, bare binary (needs the container libs) |
| `unify-qt` | Original wallet, unthemed |
| `unifyd` | Headless daemon (RPC) |

`unifyd` needs an `unify.conf` in its datadir — copy
[`config/unify.conf.example`](config/unify.conf.example) and set your own
strong `rpcpassword`. Example RPC session (local test):

```
getinfo         -> version 1030005, protocolversion 80100, blocks 0, balance 0
getbestblockhash-> 943dc625…49154f (genesis)
getbalance      -> 0
```

## Platform status

| Platform | Status |
|---|---|
| Linux (AppImage) | ✅ Works — verified running natively, no container |
| Linux (container) | ✅ Works — `scripts/run-unify-qt.sh`, `scripts/run-unifyd.sh` |
| Windows (x86-64) | ✅ Works — Qt6/OpenSSL 3 port, installer + portable zip; verified under Wine (GUI renders, wallet/datadir created, cross-open with Linux datadirs both ways after clean shutdown) |
| macOS | ❌ Not yet — Qt6 port is done, needs a macOS build/signing pass |
| Android (Lite SPV) | ✅ Available — Kotlin/Compose SPV-lite wallet (no full chain download, no staking) |
| iOS | ❌ Not yet |

## What was modernized (wallet core untouched)

Changes are confined to `cpp-source/src/qt/`, the OpenSSL 3 / modern Boost
compatibility shims listed in [`README-WINDOWS.md`](README-WINDOWS.md)
(`bignum.h`, `key.cpp`, `crypter.cpp`, `util.cpp`, `compat.h`, `base58.h`,
leveldb headers), and packaging. Chain code, consensus, genesis,
checkpoints, wallet/chainstate formats, and key handling are unchanged —
an old datadir opens in the new build and vice-versa (verified both ways
between the Linux BDB 5.3 and Windows BDB 18.1 builds).

- **Theme** — embedded dark QSS stylesheet (`modern.qss`) styled to the
  logo blues sampled from `unify-logo.jpg`: primary `#2ca0f7`, pressed
  `#1b8fe0`, highlight `#43c9fe`.
- **Logo** — the Unify mark (circular alpha mask, white "U" preserved) as
  window/taskbar icon, splash screen, and a 96×96 header logo on the Qt
  Overview page.
- **Font** — bundled Noto Sans (Regular/Bold, loaded from the Qt resource
  system in `bitcoin.cpp`) instead of depending on host fonts.
- **AppImage** — `packaging/build-appimage.sh` (see below).

Windows is built from the same tree via the Qt4 → Qt6 GUI port +
OpenSSL 1.0 → 3.x API updates, cross-compiled with MinGW-w64
(`cpp-source/CMakeLists.txt`, `cpp-source/packaging-win/`). The remaining
path to macOS is a build/signing pass on the same Qt6 port.

## Repo layout

```
cpp-source/      Original Unify v1.3.0.5 C++ source (db53729) + the Qt
                 modernization patches described above. Kernel, wallet,
                 and chain code unmodified.
rust-testing/    Incomplete Rust differential-testing port (egui GUI
                 included). NOT a wallet — see its README.
packaging/       AppRun, desktop entry, build-appimage.sh
README-WINDOWS.md  Windows Qt6 port notes + cross-build instructions
scripts/         Legacy container launchers for the bare binaries
config/          unify.conf.example (placeholder password only)
screenshots/     Verified renders of the Qt and Rust GUIs
modern.qss       The embedded dark theme (source copy)
```

## Build from source

### AppImage (recommended)

```bash
# 1. Build the wallet inside the legacy container (Ubuntu 18.04: Qt4,
#    Boost 1.65, Berkeley DB 5.3, OpenSSL 1.0, bundled LevelDB):
docker run --rm -v "$PWD/cpp-source:/work/unify-source" \
  -v "$PWD/output:/output" unify-qt4-runtime:latest /bin/bash -c \
  'cd /work/unify-source/build-qt && make -j$(nproc) && \
   cp unify-qt /output/unify-qt-modern'
#    (if linking fails on zero-byte stale objects from an interrupted
#     image build: find build -name "*.o" -size 0 -delete)

# 2. Package it:
./packaging/build-appimage.sh
# -> output/UnifyQtWallet-x86_64.AppImage
```

### Windows (MinGW-w64 cross-compile from Linux)

See [`README-WINDOWS.md`](README-WINDOWS.md) — Qt6-Windows + MinGW Boost/
OpenSSL/BDB dependencies are built in Docker, then:

```bash
cd cpp-source
cmake -S . -B build-win -DCMAKE_TOOLCHAIN_FILE=toolchain-win64.cmake \
  -DCMAKE_PREFIX_PATH=/opt/qt-win/6.7.3/mingw_64 \
  -DDEPS_WIN=/opt/deps-win -DBOOST_WIN=/tmp/boost_1_86_0
cmake --build build-win -j$(nproc)                 # -> unify-qt.exe
./packaging-win/bundle-windows.sh build-win/unify-qt.exe out
makensis packaging-win/unify.nsi                   # -> Setup .exe
```

### Rust testing port

```bash
cd rust-testing
cargo build --bin unify-gui     # read-only egui dashboard (not a wallet)
cargo test --all-targets        # 238 tests
```

![Rust egui dashboard](screenshots/rust-gui-screenshot.png)

## Rust testing port — status

[`rust-testing/`](rust-testing/) is a differential-testing port proving
byte-for-byte compatibility component by component (serialization,
transactions, script, secp256k1 verification — **238 tests passing**, with
original test vectors replayed). It is **not consensus-compatible, not a
wallet, and not a recovery tool**; unimplemented areas stay unimplemented
rather than being called compatible. See `rust-testing/README.md` for the
full scope list.

## Verified

- `unify-qt-modern` launches, initializes/opens the datadir (`blocks/`,
  `chainstate/`, `database/`, `wallet.dat`), and renders the themed main
  window with logo — on XWayland it needs `QT_X11_NO_MITSHM=1` (set by the
  launcher and by the AppImage's `AppRun`).
- The AppImage runs natively on a modern host (no container): datadir
  created/opened, window rendered (`screenshots/appimage-screenshot.png`).
- `unifyd` verified end-to-end over RPC (`getinfo`, `getbestblockhash` =
  genesis, `getbalance` = 0, clean `stop`).
- Windows build verified under Wine: GUI renders with logo/theme
  (`screenshots/windows-screenshot.png`), datadir/`wallet.dat` created,
  OpenSSL 3.0.15; a Linux-created (BDB 5.3) datadir opens in the Windows
  build and a cleanly-closed Windows-created datadir opens in the Linux
  Qt6 build — no DB recovery. (A hard-killed, uncleanly-closed datadir
  triggers normal BDB recovery on next open on any platform.)
- The same Qt6/OpenSSL 3 port also builds and runs natively on modern
  Linux (Qt 6.4, Boost 1.74+, OpenSSL 3) via the unchanged qmake build.
- Rust port: `cargo fmt --check`, `cargo test --all-targets` (238 passed),
  `cargo clippy --all-targets -- -D warnings` — all clean.

## License

MIT — see [`LICENSE`](LICENSE) (original Unify/Bitcoin Developers copyright;
Noto Sans is SIL Open Font License, bundled under `cpp-source/src/qt/res/fonts/`).
