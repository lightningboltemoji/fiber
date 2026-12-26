#!/usr/bin/env bash
# Prints the row of kLayouts (system_ffmpeg.cc) for a release of ffmpeg, and stops
# if something that's the same in the others has moved.
# Usage: core/media/system_ffmpeg/layout.sh n9.1
set -euo pipefail

dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
git clone --quiet --depth 1 --branch "$1" --filter=blob:none --sparse \
  -c advice.detachedHead=false https://github.com/FFmpeg/FFmpeg.git "$dir/ffmpeg"
git -C "$dir/ffmpeg" sparse-checkout set libavcodec libavutil
printf '#define AV_HAVE_BIGENDIAN 0\n#define AV_HAVE_FAST_UNALIGNED 1\n' \
  > "$dir/ffmpeg/libavutil/avconfig.h"

cat > "$dir/layout.c" <<'END'
#include <stddef.h>
#include <stdio.h>
#include "libavcodec/avcodec.h"

#define IS(type, field, offset) \
  _Static_assert(offsetof(type, field) == offset, #type "." #field " moved")
IS(AVPacket, pts, 8);
IS(AVPacket, data, 24);
IS(AVPacket, size, 32);
IS(AVFrame, linesize, 64);
IS(AVFrame, extended_data, 96);
IS(AVFrame, width, 104);
IS(AVFrame, height, 108);
IS(AVFrame, nb_samples, 112);
IS(AVFrame, format, 116);
IS(AVFrame, pts, 136);
IS(AVChannelLayout, nb_channels, 4);
IS(AVChannelLayout, u, 8);
IS(AVCodecContext, extradata_size, offsetof(AVCodecContext, extradata) + 8);
IS(AVFrame, color_primaries, offsetof(AVFrame, color_range) + 4);
IS(AVFrame, color_trc, offsetof(AVFrame, color_range) + 8);
IS(AVFrame, colorspace, offsetof(AVFrame, color_range) + 12);
_Static_assert(AV_CHANNEL_ORDER_NATIVE == 1 && AVCOL_RANGE_JPEG == 2 &&
                   AVERROR_EOF == -541478725 && AV_LOG_QUIET == -8 &&
                   AV_INPUT_BUFFER_PADDING_SIZE == 64,
               "a constant changed");

int main() {
  printf("{%d, %zu, %zu, %zu, %zu, %zu},\n", LIBAVCODEC_VERSION_MAJOR,
         offsetof(AVCodecContext, extradata),
         offsetof(AVFrame, sample_aspect_ratio), offsetof(AVFrame, sample_rate),
         offsetof(AVFrame, color_range), offsetof(AVFrame, ch_layout));
}
END
"${CC:-cc}" -w -I"$dir/ffmpeg" -o "$dir/layout" "$dir/layout.c"
"$dir/layout"
