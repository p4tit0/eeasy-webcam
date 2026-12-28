#!/usr/bin/env bash
# Cross compiles the PC programs for 64-bit Windows.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
target=x86_64-pc-windows-gnu

docker run --rm -v "$root:/src" -w /src -e CARGO_TARGET_DIR=/src/target/windows \
    ghcr.io/rust-cross/cargo-zigbuild sh -c "rustup default stable && rustup update stable \
        && rustup target add $target \
        && WINDRES=llvm-windres-19 AR=llvm-ar-19 cargo zigbuild --release -p eeasy -p eeasy-app --target $target \
        && chown -R $(id -u):$(id -g) /src/target/windows"

echo "$root/target/windows/$target/release/"
