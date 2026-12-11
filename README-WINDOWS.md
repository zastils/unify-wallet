# Unify Wallet — Windows build (Qt6 port)

This tree is the original Unify `v1.3.0.5-g-POS` source with a
**Qt4 → Qt6 + OpenSSL 1.0 → 3.x + Boost modernize** port, so the wallet can
be built for modern Windows (and modern Linux). The wallet/chain core is
unchanged: same genesis, checkpoints, consensus, wallet.dat (Berkeley DB)
and chainstate formats — an existing wallet datadir opens unchanged.

## What the port changed (everything outside `src/qt/` except as noted)

- `src/bignum.h` — `CBigNum` no longer inherits the (now opaque) OpenSSL
  `BIGNUM` struct; it owns a `BIGNUM*` (`m_bn`) with identical API/semantics.
- `src/key.cpp` — `ECDSA_SIG_get0`/`ECDSA_SIG_set0`, heap `BIGNUM` for the
  secret key (OpenSSL 3 opaque structs).
- `src/crypter.cpp` — heap `EVP_CIPHER_CTX_new/free` (opaque in OpenSSL 3).
- `src/base58.h`, `src/leveldb.h`, `src/leveldb.cpp`,
  `src/leveldb/include/leveldb/*.h` — member-pointer access; removed
  dynamic exception specifications (invalid in C++17).
- `src/bitcoinrpc.cpp` — current Boost.Asio/SSL API (`ssl::context(method)`
  only, `native_handle()`, `get_executor()`).
- `src/txdb-leveldb.cpp`, `src/init.cpp`, `src/main.cpp`, `src/db.cpp`,
  `src/walletdb.cpp`, `src/bitcoinrpc.cpp` — `boost::filesystem::`
  qualified (ambiguous with `std::filesystem` under C++17).
- `src/main.h` — `CBlockIndexWorkComparator::operator()` is `const`.
- `src/util.cpp` — OpenSSL 3 provider loading (`default` + `legacy` for
  RIPEMD160); on Windows sets `OPENSSL_MODULES` to `<exe dir>/ossl-modules`
  so the bundled `legacy.dll` is found. `path::is_complete()` ->
  `is_absolute()` (Boost >= 1.86).
- `src/compat.h` — `SOCKET` typedef only on non-Windows (MinGW `winsock2.h`
  already defines it with a different width).
- `src/walletdb.cpp`, `src/db.cpp` — `copy_options::overwrite_existing`
  (Boost rename); `DbEnv((u_int32_t)0)` cast (BDB 18.1 overload ambiguity).
- `src/qt/*` — Qt6 updates: `QRegularExpression`, `std::lower_bound`,
  `QDateTime::fromSecsSinceEpoch` / `QDateTime(date, QTime)`,
  `QScreen` instead of removed `QDesktopWidget`, `QActionGroup` include,
  new `QKeyEvent` argument order, `Qt::ItemFlags(0)` /
  `Qt::ItemIsUserTristate`, `std::sort`, `boost::placeholders`, and
  `QStandardPaths` includes.
- `Unify-qt.pro` — link `boost_chrono` unconditionally (modern Boost).
- `CMakeLists.txt` + `toolchain-win64.cmake` — MinGW-w64 cross-build.

## Build (container, reproducible)

All Windows dependencies are built inside the `unify-win-build2` Docker
image layered on `debian:bookworm-slim` (Qt6-Windows 6.7.3 MinGW binaries
via `aqtinstall`, Boost 1.86 MinGW static, OpenSSL 3.0.15 MinGW static,
Berkeley DB 18.1.40 `--enable-mingw` — see repo history for exact commands):

```bash
# 1. LevelDB (MinGW)
cd src/leveldb && make -j$(nproc) \
  CC=x86_64-w64-mingw32-gcc-posix CXX=x86_64-w64-mingw32-g++-posix \
  TARGET_OS=OS_WINDOWS_CROSSCOMPILE libleveldb.a libmemenv.a

# 2. Cross-compile the wallet
cmake -S . -B build-win -DCMAKE_TOOLCHAIN_FILE=toolchain-win64.cmake \
  -DCMAKE_PREFIX_PATH=/opt/qt-win/6.7.3/mingw_64 \
  -DDEPS_WIN=/opt/deps-win -DBOOST_WIN=/tmp/boost_1_86_0
cmake --build build-win -j$(nproc)   # -> unify-qt.exe

# 3. Bundle the runtime (exe + Qt6/MinGW DLLs + qwindows plugin)
./packaging-win/bundle-windows.sh build-win/unify-qt.exe out

# 4. Optional installer
makensis packaging-win/unify.nsi     # -> UnifyWallet-Setup-Windows-x86_64.exe
```

## Berkeley DB note (Windows)

Windows bundles **Berkeley DB 18.1.40** (`--enable-mingw`, Oracle's
MinGW-supported release); the Linux/AppImage builds use BDB 5.3.
Cross-compat was verified by opening a BDB-5.3-created test datadir with
the Windows build under Wine and vice versa (see the release notes).
**Back up your datadir before first opening it with a new build** — never
experiment on your only copy.

## Run

Unzip the bundle (or run the installer), then run `unify-qt.exe`.
Default datadir is `%APPDATA%\Unify\` (original behaviour); pass
`-datadir=C:\path\to\data` to use an existing wallet directory.
