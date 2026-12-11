#!/bin/bash
# Assemble the Windows bundle from a built unify-qt.exe.
# Run INSIDE the unify-win-build2 container (has Qt6-Windows + MinGW):
#   ./packaging-win/bundle-windows.sh /path/to/build/unify-qt.exe /path/to/outdir
# Produces <outdir>/UnifyWallet-Windows/ with exe + Qt6/MinGW runtime DLLs
# + Qt platform plugin, ready to zip or feed to packaging-win/unify.nsi.
set -euo pipefail
EXE="${1:?built unify-qt.exe path}"
OUT="${2:?output dir}"
QTWIN="${QTWIN:-/opt/qt-win/6.7.3/mingw_64}"
MINGW_LIB="/usr/x86_64-w64-mingw32/lib"

rm -rf "$OUT/UnifyWallet-Windows"
mkdir -p "$OUT/UnifyWallet-Windows/platforms" \
         "$OUT/UnifyWallet-Windows/styles" \
         "$OUT/UnifyWallet-Windows/imageformats" \
         "$OUT/UnifyWallet-Windows/iconengines"

cp "$EXE" "$OUT/UnifyWallet-Windows/unify-qt.exe"

# Qt runtime DLLs the wallet links (Core/Gui/Widgets/Network) + Svg (icons).
for d in Qt6Core Qt6Gui Qt6Widgets Qt6Network Qt6Svg; do
  cp "$QTWIN/bin/$d.dll" "$OUT/UnifyWallet-Windows/" 2>/dev/null || true
done

# MinGW runtime DLLs not covered by -static-libstdc++ (winpthread for std::thread)
for d in libwinpthread-1.dll libwinpthread-0.dll; do
  cp "$MINGW_LIB/$d" "$OUT/UnifyWallet-Windows/" 2>/dev/null || true
done
# Qt's own DLLs dynamically link the GCC runtime.
for d in libgcc_s_seh-1.dll libstdc++-6.dll; do
  cp "/usr/lib/gcc/x86_64-w64-mingw32/12-posix/$d" "$OUT/UnifyWallet-Windows/" 2>/dev/null ||   cp "$MINGW_LIB/$d" "$OUT/UnifyWallet-Windows/" 2>/dev/null || true
done

# Qt plugins: Windows platform integration is mandatory; the rest improve fidelity.
cp "$QTWIN/plugins/platforms/qwindows.dll" "$OUT/UnifyWallet-Windows/platforms/"
cp "$QTWIN/plugins/styles/qwindowsvistastyle.dll" "$OUT/UnifyWallet-Windows/styles/" 2>/dev/null || true
for p in qgif qjpeg qsvg qico qwebp; do
  cp "$QTWIN/plugins/imageformats/$p.dll" "$OUT/UnifyWallet-Windows/imageformats/" 2>/dev/null || true
done
cp "$QTWIN/plugins/iconengines/qsvgicon.dll" "$OUT/UnifyWallet-Windows/iconengines/" 2>/dev/null || true

# OpenSSL 3 legacy provider module (RIPEMD160). The wallet sets
# OPENSSL_MODULES to <exe dir>/ossl-modules at startup (src/util.cpp).
mkdir -p "$OUT/UnifyWallet-Windows/ossl-modules"
cp /opt/deps-win/lib64/ossl-modules/legacy.dll "$OUT/UnifyWallet-Windows/ossl-modules/"

# Sanity: list every DLL the exe imports so nothing is silently missing.
echo "--- DLL imports of unify-qt.exe ---"
x86_64-w64-mingw32-objdump -p "$OUT/UnifyWallet-Windows/unify-qt.exe" \
  | grep -i '\.dll' | sort -u || true
echo "--- Bundle ---"
ls -lhR "$OUT/UnifyWallet-Windows" | head -40
du -sh "$OUT/UnifyWallet-Windows"
