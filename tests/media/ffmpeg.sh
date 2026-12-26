#!/usr/bin/env bash
# Builds a release of ffmpeg with only what Fiber uses of it, to test Fiber with
# it on Linux (README.md). Usage: ./ffmpeg.sh n8.0, which leaves ffmpeg/n8.0/lib.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p ffmpeg && cd ffmpeg
prefix="$PWD/$1"
[[ -d "src-$1" ]] || git clone --quiet --depth 1 --branch "$1" \
  -c advice.detachedHead=false https://github.com/FFmpeg/FFmpeg.git "src-$1"
cd "src-$1"
./configure --prefix="$prefix" --enable-shared --disable-static --disable-doc \
  --disable-programs --disable-everything --disable-autodetect --disable-x86asm \
  --enable-decoder=h264,hevc,aac --enable-parser=h264,aac > configure.log
make -j"$(($(nproc) / 2))" > make.log 2>&1
make install > install.log
ls "$prefix"/lib/libavcodec.so.*
