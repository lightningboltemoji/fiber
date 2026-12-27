#!/usr/bin/env bash
# Builds Fiber's UI (core/frontend) into chromium/src/out/<dir>, where the browser
# loads it from as it starts: beside it on Linux, and in the app's framework on
# the Mac.
# Usage: scripts/build_frontend.sh [out_dir_name]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$ROOT/chromium/src"
OUT="${1:-Release}"
DIR="$SRC/out/$OUT"
LIB=libfiber_ui.so
if [[ "$(uname)" == Darwin || "$OUT" == *-mac ]]; then
  LIB=libfiber_ui.dylib
  app="$(sed -n 's/^PRODUCT_FULLNAME=//p' "$ROOT/core/branding/BRANDING")"
  DIR="$DIR/$app.app/Contents/Frameworks/$app Framework.framework/Libraries"
  export MACOSX_DEPLOYMENT_TARGET=27.0
  mkdir -p "$DIR/"
fi

# From within, so that rustup picks rust-toolchain.toml's.
cd "$ROOT/core/frontend"

if [[ "$OUT" == *-arm64 && "$(uname -sm)" == "Linux x86_64" ]]; then
  # With Chromium's clang and its sysroot for ARM.
  target=aarch64-unknown-linux-gnu
  sysroot="$SRC/build/linux/debian_bullseye_arm64-sysroot"
  clang="$SRC/third_party/llvm-build/Release+Asserts/bin/clang"
  rustup target add "$target" 2>/dev/null
  export CC_aarch64_unknown_linux_gnu="$clang"
  export CFLAGS_aarch64_unknown_linux_gnu="--target=$target --sysroot=$sysroot"
  export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$clang"
  export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-Clink-arg=--target=$target \
    -Clink-arg=--sysroot=$sysroot -Clink-arg=-fuse-ld=lld"
  cargo build --release --lib --target "$target"
  built="target/$target/release/$LIB"
elif [[ "$OUT" == *-mac && "$(uname)" == Linux ]]; then
  # With Chromium's clang and the SDK it builds with.
  target=aarch64-apple-darwin
  developer="$SRC/build/mac_files/xcode_binaries/Contents/Developer"
  export SDKROOT="$developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk"
  rustup target add "$target" 2>/dev/null
  export CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER="$SRC/third_party/llvm-build/Release+Asserts/bin/clang"
  export CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS="-Clink-arg=--target=arm64-apple-macos$MACOSX_DEPLOYMENT_TARGET \
    -Clink-arg=-isysroot -Clink-arg=$SDKROOT -Clink-arg=-fuse-ld=lld"
  cargo build --release --lib --target "$target"
  built="target/$target/release/$LIB"
else
  cargo build --release --lib
  built="target/release/$LIB"
fi

# Moved into place, as a browser that's running has the old one open.
cp "$built" "$DIR/$LIB.new"
mv "$DIR/$LIB.new" "$DIR/$LIB"
