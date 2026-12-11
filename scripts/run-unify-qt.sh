#!/bin/bash
# Launch the finished Unify Qt wallet (original 1.3.0.5) from the legacy
# Ubuntu 18.04 runtime image, with host X11 and a persistent data directory.
set -e
mkdir -p "$(dirname "$0")/data"
xhost +SI:localuser:root >/dev/null 2>&1 || true
exec docker run --rm \
  -e DISPLAY="${DISPLAY:-:0}" -e QT_X11_NO_MITSHM=1 \
  -v /tmp/.X11-unix:/tmp/.X11-unix \
  -v "$(dirname "$0")/output:/output" \
  -v "$(dirname "$0")/data:/data" \
  unify-qt4-runtime:latest \
  /output/unify-qt-modern -datadir=/data "$@"
