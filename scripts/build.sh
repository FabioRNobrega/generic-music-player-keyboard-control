#!/usr/bin/env sh
# Build the static Linux binary into dist/.
# Order: podman -> docker -> host cargo -> user-local rustup (last resort).
# Containers are used ONLY to compile; the tool always runs on the host.
# Usage: scripts/build.sh [build|test]
set -eu

MODE="${1:-build}"
cd "$(dirname "$0")/.."
RUST_IMAGE="docker.io/library/rust:1.100.1-alpine3.25"
BUILD_TAG="localhost/global-media-shortcuts-build"
TARGET="x86_64-unknown-linux-musl"

engine=""
if [ -z "${GMS_NO_CONTAINER:-}" ]; then
    for e in podman docker; do
        if command -v "$e" >/dev/null 2>&1 && "$e" info >/dev/null 2>&1; then engine="$e"; break; fi
    done
fi

if [ -n "$engine" ]; then
    echo ">> Using $engine with pinned image $RUST_IMAGE (build-only container)"
    user=""; [ "$engine" = docker ] && user="--user $(id -u):$(id -g)"
    if [ "$MODE" = test ]; then
        # shellcheck disable=SC2086
        exec "$engine" run --rm $user -v "$PWD":/src:Z -w /src \
            -e CARGO_HOME=/tmp/cargo -e CARGO_TARGET_DIR=/tmp/target \
            "$RUST_IMAGE" cargo test --locked
    fi
    mkdir -p dist
    "$engine" build -f Containerfile --build-arg RUST_IMAGE="$RUST_IMAGE" \
        --target export --output type=local,dest=dist -t "$BUILD_TAG" .
    echo ">> Built dist/global-media-shortcuts"
    exit 0
fi

if ! command -v cargo >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then
    PATH="$HOME/.cargo/bin:$PATH"
fi
if ! command -v cargo >/dev/null 2>&1; then
    echo ">> No working podman/docker and no cargo found."
    echo ">> Installing a user-local Rust toolchain via rustup into ~/.cargo (no root)."
    command -v curl >/dev/null 2>&1 || { echo "error: curl is required" >&2; exit 1; }
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path
    PATH="$HOME/.cargo/bin:$PATH"
fi
echo ">> Using host cargo ($(cargo --version))"
if [ "$MODE" = test ]; then exec cargo test --locked; fi
rustup target add "$TARGET" >/dev/null 2>&1 || true
cargo build --release --locked --target "$TARGET"
mkdir -p dist
cp "target/$TARGET/release/global-media-shortcuts" dist/
echo ">> Built dist/global-media-shortcuts"
