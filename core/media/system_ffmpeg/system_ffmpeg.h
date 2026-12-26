#ifndef FIBER_MEDIA_SYSTEM_FFMPEG_SYSTEM_FFMPEG_H_
#define FIBER_MEDIA_SYSTEM_FFMPEG_SYSTEM_FFMPEG_H_

#include <stddef.h>
#include <stdint.h>

#include <memory>
#include <string_view>

#include "base/component_export.h"
#include "base/containers/span.h"
#include "base/functional/function_ref.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/raw_span.h"

struct AVCodecContext;
struct AVFrame;

// H.264, HEVC and AAC on Linux, decoded by the ffmpeg that's installed there, which
// Fiber doesn't ship (see .agents/MEDIA.md).
namespace fiber {

// Loads ffmpeg, if there's one it knows. In the zygote, for the renderers it
// forks, whose sandbox keeps them from opening files.
COMPONENT_EXPORT(FIBER_SYSTEM_FFMPEG) void PreloadSystemFfmpeg();

enum class SystemCodec { kH264, kHevc, kAac };

// Processes that haven't loaded ffmpeg, such as the browser's, assume it does.
COMPONENT_EXPORT(FIBER_SYSTEM_FFMPEG)
bool SystemFfmpegDecodes(SystemCodec codec);

// A video frame or some audio, in ffmpeg's memory, which this keeps. It can go
// on any thread.
class COMPONENT_EXPORT(FIBER_SYSTEM_FFMPEG) SystemFfmpegFrame {
 public:
  explicit SystemFfmpegFrame(AVFrame* frame);
  SystemFfmpegFrame(SystemFfmpegFrame&& other);
  SystemFfmpegFrame& operator=(SystemFfmpegFrame&&) = delete;
  ~SystemFfmpegFrame();

  // The first `size` bytes of a plane.
  base::span<const uint8_t> plane(size_t index, size_t size) const;

  // Video. Formats are by ffmpeg's names, and colors by H.273's numbers.
  std::string_view pixel_format() const;
  int width() const;
  int height() const;
  size_t stride(size_t plane) const;
  int64_t pts() const;
  struct Color {
    // 2 is the whole range.
    int range, primaries, transfer, matrix;
  };
  Color color() const;
  struct Ratio {
    int num, den;
  };
  Ratio pixel_aspect_ratio() const;

  // Audio. The mask has a bit for each speaker, or is 0 if it isn't known.
  std::string_view sample_format() const;
  int sample_rate() const;
  int samples() const;
  int channels() const;
  uint64_t channel_mask() const;

 private:
  raw_ptr<AVFrame> frame_;
};

// Decodes a stream.
class COMPONENT_EXPORT(FIBER_SYSTEM_FFMPEG) SystemFfmpegDecoder {
 public:
  struct Options {
    // As in the container: an avcC box's or an AudioSpecificConfig.
    base::raw_span<const uint8_t> extra_data;
    // Audio's, which AAC-LD and AAC-ELD need.
    int sample_rate = 0;
    // Video's. Low delay may drop frames that are out of order.
    int threads = 1;
    bool low_delay = false;
  };
  // Null if ffmpeg can't.
  static std::unique_ptr<SystemFfmpegDecoder> Create(SystemCodec codec,
                                                     const Options& options);

  SystemFfmpegDecoder(const SystemFfmpegDecoder&) = delete;
  SystemFfmpegDecoder& operator=(const SystemFfmpegDecoder&) = delete;
  ~SystemFfmpegDecoder();

  enum class Status {
    kOk,
    // It didn't take the packet, or `on_frame` returned false.
    kFailed,
    // Some of what it had to decode was damaged.
    kDamaged,
  };
  // Decodes a packet, or what's left if it's empty, and gives `on_frame` each
  // frame that's ready.
  Status Decode(base::span<const uint8_t> packet,
                int64_t pts,
                base::FunctionRef<bool(SystemFfmpegFrame)> on_frame);
  // Drops what it has, to go on from somewhere else.
  void Flush();

 private:
  explicit SystemFfmpegDecoder(AVCodecContext* context);

  raw_ptr<AVCodecContext> context_;
};

}  // namespace fiber

#endif  // FIBER_MEDIA_SYSTEM_FFMPEG_SYSTEM_FFMPEG_H_
