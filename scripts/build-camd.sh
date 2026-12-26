#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
target=armv7-unknown-linux-musleabihf

docker run --rm --user "$(id -u):$(id -g)" \
    -v "$root:/src" -w /src \
    -e CARGO_TARGET_DIR=/src/target/docker \
    -e CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER=rust-lld \
    rust:1 sh -c "rustup target add $target \
        && cargo build --release -p camd --target $target"

echo "$root/target/docker/$target/release/camd"
