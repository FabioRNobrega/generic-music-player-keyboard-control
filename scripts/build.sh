#!/usr/bin/env sh
# Build the binary into dist/ (Linux: static musl binary; macOS: an app bundle).
# Order: podman -> docker -> host cargo -> user-local rustup (last resort).
# Containers are used ONLY to compile; the tool always runs on the host.
# Usage: scripts/build.sh [build|test]
set -eu

MODE="${1:-build}"
cd "$(dirname "$0")/.."
RUST_IMAGE="docker.io/library/rust:1.100.1-alpine3.25"
BUILD_TAG="localhost/global-media-shortcuts-build"
BUNDLE_ID="io.github.fabiornobrega.global-media-shortcuts"
APP="dist/Global Media Shortcuts.app"
OS="$(uname -s)"

engine=""
if [ -z "${GMS_NO_CONTAINER:-}" ]; then
    for e in podman docker; do
        if command -v "$e" >/dev/null 2>&1 && "$e" info >/dev/null 2>&1; then engine="$e"; break; fi
    done
fi
user=""; [ "$engine" = docker ] && user="--user $(id -u):$(id -g)"

# macOS: wrap dist/global-media-shortcuts in a background-only app bundle and
# sign it ad hoc with a stable identifier (codesign ships with macOS).
make_bundle() {
    version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
    rm -rf "$APP"
    mkdir -p "$APP/Contents/MacOS"
    cp dist/global-media-shortcuts "$APP/Contents/MacOS/global-media-shortcuts"
    sed "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
    /usr/bin/codesign --force --sign - --identifier "$BUNDLE_ID" "$APP"
    echo ">> Built $APP"
}

if [ "$OS" = Darwin ]; then
    if ! SDK="$(xcrun --show-sdk-path 2>/dev/null)" || [ ! -d "$SDK" ]; then
        echo "error: the macOS SDK was not found. Install the Xcode Command Line Tools: xcode-select --install" >&2
        exit 1
    fi
    SDK="$(cd "$SDK" && pwd -P)"
    if [ -n "$engine" ]; then
        echo ">> Using $engine with pinned image $RUST_IMAGE (build-only container)"
        if [ "$MODE" = test ]; then
            "$engine" build -q -f Containerfile.macos --build-arg RUST_IMAGE="$RUST_IMAGE" \
                --target toolchain-macos -t "$BUILD_TAG-macos" . >/dev/null
            # Unit tests run natively on Linux (all pure modules, including the
            # macOS ones); `cargo check` type-checks the macOS-only FFI/agent code.
            # shellcheck disable=SC2086
            exec "$engine" run --rm $user -v "$PWD":/src -w /src \
                -e CARGO_HOME=/tmp/cargo -e CARGO_TARGET_DIR=/tmp/target \
                "$BUILD_TAG-macos" sh -c 'cargo test --locked && cargo check --locked --target aarch64-apple-darwin'
        fi
        echo ">> Cross-compiling for macOS (aarch64-apple-darwin) with SDK $(basename "$SDK") (read-only, build step only)"
        mkdir -p dist
        "$engine" build -f Containerfile.macos --build-arg RUST_IMAGE="$RUST_IMAGE" \
            --build-context sdk="$SDK" --target export-macos --output type=local,dest=dist .
    else
        if ! command -v cargo >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then PATH="$HOME/.cargo/bin:$PATH"; fi
        if ! command -v cargo >/dev/null 2>&1; then
            echo ">> No working podman/docker and no cargo found."
            echo ">> Installing a user-local Rust toolchain via rustup into ~/.cargo (no root)."
            curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path
            PATH="$HOME/.cargo/bin:$PATH"
        fi
        echo ">> Using host cargo ($(cargo --version))"
        if [ "$MODE" = test ]; then exec cargo test --locked; fi
        cargo build --release --locked
        mkdir -p dist
        cp target/release/global-media-shortcuts dist/
    fi
    make_bundle
    exit 0
fi

if [ -n "$engine" ]; then
    echo ">> Using $engine with pinned image $RUST_IMAGE (build-only container)"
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
TARGET="x86_64-unknown-linux-musl"
rustup target add "$TARGET" >/dev/null 2>&1 || true
cargo build --release --locked --target "$TARGET"
mkdir -p dist
cp "target/$TARGET/release/global-media-shortcuts" dist/
echo ">> Built dist/global-media-shortcuts"
