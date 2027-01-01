#!/usr/bin/env bash
# Configure (first run only) and build Fiber into chromium/src/out/<dir>.
# Usage: [JOBS=n] scripts/build_chromium.sh [out_dir_name] [target]
#   out/Release is the self-contained build `make app` packages; any other out
#   dir (out/Default) gets the debugging config. On Linux, one whose name ends
#   in -arm64 (out/Release-arm64) is built for ARM, and in -mac
#   (out/Release-mac) for the Mac.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="out/${1:-Release}"
TARGET="${2:-chrome}"
export PATH="$ROOT/depot_tools:$PATH"

if [[ "$(uname)" == Darwin ]]; then
  ARGS=//fiber/build/args.gni
  # Below the 15-core default: heavy C++ (chrome/browser, blink, v8) peaks ~1 GB
  # per compile, and 15 of those plus siso itself crowd 24 GB of RAM.
  JOBS="${JOBS:-12}"

  # Hold off idle sleep until this script exits (lid-close still sleeps).
  caffeinate -i -w $$ &

  # ANGLE compiles Metal shaders; since Xcode 26 the Metal compiler is a separate download.
  if ! xcrun metal --version >/dev/null 2>&1; then
    echo "error: Metal toolchain missing. Run: xcodebuild -downloadComponent MetalToolchain" >&2
    exit 1
  fi
else
  ARGS=//fiber/build/args_linux.gni
  if [[ "$OUT" == *-mac ]]; then
    ARGS=//fiber/build/args.gni
    SDK="$ROOT/chromium/src/build/mac_files/xcode_binaries/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk"
    if [[ ! -d "$SDK" ]]; then
      echo "error: no macOS SDK in chromium/src/build/mac_files; copy one from a Mac" >&2
      exit 1
    fi
  fi
  # If memory runs out, the kernel kills a compiler, not the desktop.
  echo 1000 > /proc/self/oom_score_adj
  # As many as there's 1.5 GB of RAM for, with 4 to spare: a run of Blink's files
  # takes over 1 GB each.
  if [[ -z "${JOBS:-}" ]]; then
    JOBS=$(( ($(awk '/^MemTotal/ { print $2 }' /proc/meminfo) / 1048576 - 4) * 2 / 3 ))
    (( JOBS < $(nproc) )) || JOBS="$(nproc)"
  fi
fi

# Apply what changed in patches/chromium/ (a pull, say) since the last build.
"$ROOT/scripts/apply_patches.sh"

cd "$ROOT/chromium/src"

if [[ "$OUT" == out/Release* ]]; then
  # A failed DCHECK crashes the browser. Symbols are over 40% of the binary;
  # the linker keeps an unstripped copy beside it, <name>.unstripped.
  config='import("//fiber/build/args_release.gni")
is_component_build = false
dcheck_always_on = false
enable_stripping = true'
  if [[ "$ARGS" == */args_linux.gni ]]; then
    # Chromium's ThinLTO needs lld, and mold is the default.
    config+='
use_mold = false'
    pgo_target=linux
  else
    pgo_target=mac-arm
  fi
  # The profiles for this Chromium, if they aren't here yet. V8 builds without
  # its own if it's missing, and doesn't say so.
  python3 tools/update_pgo_profiles.py --target="$pgo_target" update \
    --gs-url-base=chromium-optimization-profiles/pgo_profiles
  python3 v8/tools/builtins-pgo/download_profiles.py download --quiet \
    --check-v8-revision --depot-tools third_party/depot_tools
else
  config='is_component_build = true'
fi
if [[ "$OUT" == *-arm64 ]]; then
  config+='
target_cpu = "arm64"'
elif [[ "$OUT" == *-mac && "$(uname)" == Linux ]]; then
  # Chromium only looks for the SDK in build/mac_files on Google's machines,
  # and only for the version Chrome is built with.
  read -r sdk_version sdk_build <<< "$(python3 -c 'import plistlib, sys
sdk = plistlib.load(open(sys.argv[1], "rb"))
print(sdk["ProductVersion"], sdk["ProductBuildVersion"])' \
    "$SDK/System/Library/CoreServices/SystemVersion.plist")"
  config+="
target_os = \"mac\"
target_cpu = \"arm64\"
use_system_xcode = false
mac_sdk_official_version = \"$sdk_version\"
mac_sdk_official_build_version = \"$sdk_build\""
fi
args="import(\"$ARGS\")
is_debug = false
$config
symbol_level = 0
blink_symbol_level = 0
v8_symbol_level = 0"

# A release build's are always these, so that every machine's are alike. To
# change another's after it's first built, edit its args.gn and re-run.
if [[ ! -f "$OUT/args.gn" ||
    ("$OUT" == out/Release* && "$(< "$OUT/args.gn")" != "$args") ]]; then
  mkdir -p "$OUT"
  echo "$args" > "$OUT/args.gn"
fi
# The build runs it again itself when args.gn changes.
[[ -f "$OUT/build.ninja" ]] || gn gen "$OUT"

# Each Blink generate_bindings action spawns a cpu_count() multiprocessing pool
# (~230 MB per worker), and all 11 become ready at once: 20+ GB at full -j,
# enough to panic the machine. Run them two at a time first (no-op if current).
autoninja -C "$OUT" -j 2 third_party/blink/renderer/bindings:generate_bindings_all

autoninja -C "$OUT" -j "$JOBS" "$TARGET"

# Bump the bundle's mtime, as Xcode does: LaunchServices and the Dock key their
# cached app icon on it, and ninja only rewrites files inside the bundle, so
# without this a changed icon never reaches the Dock.
if [[ -d "$OUT/Fiber.app" ]]; then
  touch "$OUT/Fiber.app"
fi

if [[ "$TARGET" == chrome ]]; then
  "$ROOT/scripts/build_frontend.sh" "${OUT#out/}"
fi
