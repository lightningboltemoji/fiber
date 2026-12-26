#!/bin/sh
# Starts Fiber from the lib/fiber beside the bin/ that this is in.
here="$(dirname "$(readlink -f "$0")")"
exec "$here/../lib/fiber/fiber" --ozone-platform=wayland "$@"
