#!/bin/bash
# Runs fiber.py in the Tart VM $1, with $OUT's Fiber (Release's by default), and brings back its
# pictures. The rest of the arguments are its own.
set -euo pipefail
cd "$(dirname "$0")/../.."
host=${1:?"say which: make test-mac VM=<name>"}.tart
shift
ssh "$host" 'mkdir -p fiber-test'
rsync -a --delete "chromium/src/out/${OUT:-Release}/Fiber.app" "$host:fiber-test/"
mkdir -p tests/mac/out
swiftc -O -target arm64-apple-macos27.0 tests/mac/fingers.swift -o tests/mac/out/fingers
rsync -a --delete --exclude '*.png' --exclude linux --exclude media tests "$host:fiber-test/"
code=0
ssh "$host" "PATH=/opt/homebrew/bin:\$PATH PYTHONPATH=fiber-test/tests \
  python3 -u fiber-test/tests/mac/fiber.py $*" || code=$?
rsync -a --delete --include '*.png' --exclude '*' "$host:fiber-test/tests/mac/out/" tests/mac/out/
exit $code
