#!/usr/bin/env bash
# Launches the built browser against a dev profile kept in chromium/dev-profile.
# Usage: [OUT=Release] [PROFILE=dir] scripts/run.sh [start-url] [switches...]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${OUT:-Release}"

if [[ "$(uname)" == Darwin ]]; then
  # --use-mock-keychain: avoid the macOS Keychain prompt on unsigned dev builds.
  browser=("$ROOT/chromium/src/out/$OUT/Fiber.app/Contents/MacOS/Fiber"
    --use-mock-keychain)
else
  # Over SSH, on the desktop that's logged in there.
  export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
  export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-1}"
  # --password-store=basic: likewise for the desktop's keyring.
  browser=("$ROOT/chromium/src/out/$OUT/chrome"
    --ozone-platform=wayland --password-store=basic)
fi

exec "${browser[@]}" \
  --user-data-dir="${PROFILE:-$ROOT/chromium/dev-profile}" \
  --no-first-run \
  --no-default-browser-check \
  "$@"
