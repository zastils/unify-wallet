#!/bin/bash
# Build UnifyQtWallet-x86_64.AppImage from the modern Qt wallet binary.
#
# Expects:
#   - Docker image `unify-qt4-runtime` (Ubuntu 18.04 with Qt4/Boost/BDB/OpenSSL 1.0)
#   - cpp-source/  (this repo) and output/unify-qt-modern (built binary)
#   - network access inside the container (apt + appimagetool download)
#
# The glibc family (libc/libm/libpthread/libdl/librt/ld-linux) is deliberately
# NOT bundled: the AppImage uses the host's glibc, like a normal AppImage.
set -euo pipefail
cd "$(dirname "$0")/.."

docker run --rm -v "$PWD:/work/app" -v "$PWD/cpp-source:/work/unify-source" \
  unify-qt4-runtime:latest /bin/bash -c '
set -e
apt-get install -y -qq squashfs-tools >/dev/null 2>&1
cd /work/app
rm -rf AppDir
mkdir -p AppDir/usr/bin AppDir/usr/lib \
  AppDir/usr/share/icons/hicolor/256x256/apps AppDir/usr/share/applications
cp output/unify-qt-modern AppDir/usr/bin/unify-qt
chmod +x AppDir/usr/bin/unify-qt
ldd AppDir/usr/bin/unify-qt | awk "/=> \//{print \$3}" | while read lib; do
  case "$lib" in
    */libpthread*|*/libdl*|*/librt*|*/libm-*|*/libm.so*|*/libmvec*|*/libc-*|*/libc.so*|*/ld-linux*) ;;
    *) cp -L "$lib" AppDir/usr/lib/ ;;
  esac
done
mkdir -p AppDir/usr/lib/qt4
cp -r /usr/lib/x86_64-linux-gnu/qt4/plugins AppDir/usr/lib/qt4/plugins
cp /work/unify-source/src/qt/res/icons/unify.png \
  AppDir/usr/share/icons/hicolor/256x256/apps/unify.png
cp /work/unify-source/src/qt/res/icons/unify.png AppDir/unify.png
cp packaging/unify-qt.desktop AppDir/unify-qt.desktop
cp packaging/unify-qt.desktop AppDir/usr/share/applications/
cp packaging/AppRun AppDir/AppRun
chmod +x AppDir/AppRun AppDir/usr/bin/unify-qt
curl -sL -o /tmp/appimagetool \
  https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
chmod +x /tmp/appimagetool
mkdir -p output
APPIMAGE_EXTRACT_AND_RUN=1 /tmp/appimagetool AppDir output/UnifyQtWallet-x86_64.AppImage
ls -la output/UnifyQtWallet-x86_64.AppImage
'
echo "Built: output/UnifyQtWallet-x86_64.AppImage"
