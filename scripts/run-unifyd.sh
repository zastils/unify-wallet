#!/bin/bash
# Launch the headless unifyd daemon. Requires rpcuser/rpcpassword in
# data/unify.conf (the daemon prints a generated suggestion if missing).
set -e
mkdir -p "$(dirname "$0")/data"
exec docker run --rm \
  -p 127.0.0.1:19332:19332 \
  -v "$(dirname "$0")/output:/output" \
  -v "$(dirname "$0")/data:/data" \
  unify-qt4-runtime:latest \
  /output/unifyd -datadir=/data "$@"
