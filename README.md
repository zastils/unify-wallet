# Unify Wallet

<p align="center">
  <img src="unify-logo.png" width="128" alt="Unify logo">
</p>

The original **Unify** cryptocurrency wallet (`v1.3.0.5-g-POS`, proof-of-stake),
modernized on the outside and kept identical on the inside: same chain,
same wallet format, same keys, same databases. The wallet core is the
original C++ code, untouched. Everything in this repo is a presentation and
packaging layer on top of it — a dark logo-blue Qt theme, the Unify logo as
icon/splash, a bundled font, and a portable Linux **AppImage** so the wallet
runs on a modern distro with no container and no legacy libraries to install.

![Modern Qt wallet on the Overview page](screenshots/qt-loaded.png)

## Download & run (Linux AppImage)

1. Download **`UnifyQtWallet-x86_64.AppImage`** from the
   [latest release](https://github.com/zastils/unify-wallet/releases/latest)
   (16 MB — the Qt wallet with Qt4/Boost/Berkeley DB/OpenSSL 1.0 libraries
   bundled inside; the host glibc is used, as with any AppImage).
2. Make it executable and run it:

   ```bash
   chmod +x UnifyQtWallet-x86_64.AppImage
   ./UnifyQtWallet-x86_64.AppImage                      # data in ~/.unifyV2
   ./UnifyQtWallet-x86_64.AppImage -datadir=/path/to/data   # existing wallet
   ```

3. Optional — appear in your apps menu (GNOME/KDE/Hyprland launchers):

   ```bash
   mkdir -p ~/.local/share/applications \
            ~/.local/share/icons/hicolor/256x256/apps
   cp UnifyQtWallet-x86_64.AppImage ~/.local/bin/
   cp unify-logo.png ~/.local/share/icons/hicolor/256x256/apps/unify.png
   cat > ~/.local/share/applications/unify-qt.desktop <<'EOF'
   [Desktop Entry]
   Type=Application
   Name=Unify Wallet
   Comment=Unify cryptocurrency wallet (modern themed build)
   Exec=/home/YOU/.local/bin/UnifyQtWallet-x86_64.AppImage -datadir=/home/YOU/.unifyV2
   Icon=/home/YOU/.local/share/icons/hicolor/256x256/apps/unify.png
   Terminal=false
   Categories=Finance;Office;
   StartupWMClass=Unify-qt
   EOF
   ```

> **Existing wallet from the container build?** The old Docker launcher
> created `data/` as root. Before opening that same datadir with the
> AppImage (which runs as your user), fix ownership once:
> `sudo chown -R $USER:$USER /path/to/data`
> Otherwise the wallet errors with a datadir-lock failure.

![AppImage running natively on the host](screenshots/appimage-screenshot.png)

## Other downloads

The [latest release](https://github.com/zastils/unify-wallet/releases/latest)
also carries the bare binaries (Linux x86-64 ELF, for use with the legacy
`unify-qt4-runtime` container — see `scripts/`):

| Asset | Contents |
|---|---|
| `UnifyQtWallet-x86_64.AppImage` | Modern wallet, self-contained (recommended) |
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
| Windows / macOS | ❌ Not yet — needs the Qt4→Qt6 + OpenSSL 3 port (see below) |
| Mobile | ❌ Not yet — needs a light-client design (a phone can't run the full node) |

## What was modernized (wallet core untouched)

All changes are confined to `cpp-source/src/qt/` plus packaging. Chain code,
consensus, genesis, checkpoints, wallet/chainstate formats, and key handling
are byte-for-byte the original — an old datadir opens in the new build and
vice-versa.

- **Theme** — embedded dark QSS stylesheet (`modern.qss`) styled to the
  logo blues sampled from `unify-logo.jpg`: primary `#2ca0f7`, pressed
  `#1b8fe0`, highlight `#43c9fe`.
- **Logo** — the Unify mark (circular alpha mask, white "U" preserved) as
  window/taskbar icon, splash screen, and a 96×96 header logo on the Qt
  Overview page.
- **Font** — bundled Noto Sans (Regular/Bold, loaded from the Qt resource
  system in `bitcoin.cpp`) instead of depending on host fonts.
- **AppImage** — `packaging/build-appimage.sh` (see below).

The port path to Windows/macOS is the GUI layer only: Qt4 → Qt6 in
`src/qt/`, OpenSSL 1.0 → 3.x API updates in `key.cpp`, Berkeley DB 5.3 built
from source and bundled per-platform (preserving `wallet.dat` compatibility),
and installers (Inno Setup / signed `.dmg`) driven by a CI matrix.

## Repo layout

```
cpp-source/      Original Unify v1.3.0.5 C++ source (db53729) + the Qt
                 modernization patches described above. Kernel, wallet,
                 and chain code unmodified.
rust-testing/    Incomplete Rust differential-testing port (egui GUI
                 included). NOT a wallet — see its README.
packaging/       AppRun, desktop entry, build-appimage.sh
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
- Rust port: `cargo fmt --check`, `cargo test --all-targets` (238 passed),
  `cargo clippy --all-targets -- -D warnings` — all clean.

## License

MIT — see [`LICENSE`](LICENSE) (original Unify/Bitcoin Developers copyright;
Noto Sans is SIL Open Font License, bundled under `cpp-source/src/qt/res/fonts/`).
