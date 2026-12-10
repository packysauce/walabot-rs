#!/usr/bin/env bash
# Build and run the vendor SDK under armhf emulation.
#
#   tools/vendor-harness/run.sh          build once, run the probe
#   tools/vendor-harness/run.sh bash     interactive shell in the same image
#
# Needs Docker (or podman) with arm/v7 emulation — Docker Desktop on Apple
# Silicon and Docker on any x86_64 Linux both provide it. Takes a few minutes
# the first time; the image is cached afterwards.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
image=${WALABOT_VENDOR_IMAGE:-walabot-vendor:1.2.0}

runtime=docker
command -v docker >/dev/null 2>&1 || runtime=podman

if ! "$runtime" image inspect "$image" >/dev/null 2>&1; then
  echo "building $image (first run downloads the deb) ..."
  "$runtime" build --platform linux/arm/v7 -t "$image" "$here"
fi

if [ "${1:-}" = "bash" ]; then
  exec "$runtime" run --rm -it --platform linux/arm/v7 --entrypoint bash "$image"
fi

exec "$runtime" run --rm --platform linux/arm/v7 "$image"
