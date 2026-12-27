#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
target=armv7-unknown-linux-gnueabihf

docker run --rm -v "$root:/src" -w /src -e CARGO_TARGET_DIR=/src/target/camera \
    ghcr.io/rust-cross/cargo-zigbuild sh -c "rustup target add $target \
        && cargo zigbuild --release -p probe -p webcam --target $target.2.25 \
        && chown -R $(id -u):$(id -g) /src/target/camera"

echo "$root/target/camera/$target/release/"
