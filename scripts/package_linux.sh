#!/usr/bin/env bash
# Puts a Linux build and what it needs beside it into a folder laid out like
# /usr/local, which runs from anywhere: bin/, lib/fiber/ and share/.
# Usage: scripts/package_linux.sh <out_dir_name> <folder>
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$ROOT/chromium/src"
OUT="$SRC/out/$1"
TO="$2"
STRIP="$SRC/third_party/llvm-build/Release+Asserts/bin/llvm-strip"

rm -rf "$TO"
mkdir -p "$TO/bin" "$TO/lib/fiber" "$TO/share/applications"

# What Chromium says it reads as it runs, less its tests' and its debugging's.
export PATH="$ROOT/depot_tools:$PATH"
(cd "$SRC" && gn desc "$OUT" //chrome:chrome runtime_deps) \
  | sed 's|^\./||' | sort -u \
  | grep -v '^\.\./\|^gen/\|^pyproto/\|\.info$\|mock_icd\|validation' \
  | (cd "$OUT" && tar -c --files-from=- --ignore-failed-read 2>/dev/null) \
  | tar -x -C "$TO/lib/fiber"
cp "$OUT/libfiber_ui.so" "$TO/lib/fiber/"
mv "$TO/lib/fiber/chrome" "$TO/lib/fiber/fiber"
find "$TO/lib/fiber" -maxdepth 1 -type f -perm -u+x -exec "$STRIP" {} +

install -m 755 "$ROOT/core/branding/linux/fiber.sh" "$TO/bin/fiber"
install -m 644 "$ROOT/core/branding/linux/fiber.desktop" "$TO/share/applications/"
icons="$ROOT/core/branding/icon/Assets.xcassets/Icon.iconset"
install -Dm 644 "$icons/icon_256x256.png" "$TO/share/icons/hicolor/256x256/apps/fiber.png"
install -Dm 644 "$icons/icon_256x256@2x.png" "$TO/share/icons/hicolor/512x512/apps/fiber.png"
