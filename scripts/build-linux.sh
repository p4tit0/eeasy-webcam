#!/usr/bin/env bash
# Builds the PC programs for 64-bit Linux, for distributions with glibc 2.31 or newer.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
target=x86_64-unknown-linux-gnu

docker run --rm -v "$root:/src" -w /src -e CARGO_TARGET_DIR=/src/target/linux \
    ghcr.io/rust-cross/cargo-zigbuild sh -c "rustup default stable && rustup update stable \
        && cargo zigbuild --release -p eeasy -p eeasy-app --target $target.2.31 \
        && chown -R $(id -u):$(id -g) /src/target/linux"

echo "$root/target/linux/$target/release/"
