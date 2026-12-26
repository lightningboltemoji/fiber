#include "fiber/media/system_ffmpeg/system_ffmpeg.h"

#include <dlfcn.h>
#include <errno.h>
#include <stdlib.h>

#include <algorithm>
#include <initializer_list>
#include <limits>
#include <optional>
#include <string>
#include <type_traits>
#include <utility>

#include "base/compiler_specific.h"
#include "base/logging.h"
#include "base/numerics/safe_conversions.h"
#include "base/strings/string_number_conversions.h"
#include "third_party/abseil-cpp/absl/cleanup/cleanup.h"

struct AVCodec;
struct AVDictionary;
struct AVPacket;

namespace fiber {

namespace {

// A path to use instead, for one that's somewhere else, or to test others.
constexpr char kPathVariable[] = "FIBER_LIBAVCODEC";

constexpr int kErrorEndOfFile = -541478725;  // AVERROR_EOF
constexpr int kErrorAgain = -EAGAIN;
constexpr int kLogQuiet = -8;
constexpr size_t kInputPadding = 64;

// Where fields are in ffmpeg's structs, which only change with libavcodec's
// major version. layout.sh prints the row for one.
struct Layout {
  int version;
  size_t context_extradata;
  size_t frame_aspect_ratio;
  size_t frame_sample_rate;
  size_t frame_color;
  size_t frame_channels;
};
constexpr Layout kLayouts[] = {
    {63, 72, 124, 180, 280, 384},  // ffmpeg 9
    {62, 72, 124, 180, 280, 384},  // ffmpeg 8
    {61, 72, 128, 192, 296, 408},  // ffmpeg 7
    {60, 88, 128, 208, 320, 448},  // ffmpeg 6
};
// The same in all of those.
constexpr size_t kContextExtradataSize = 8;  // After extradata.
constexpr size_t kPacketPts = 8;
constexpr size_t kPacketData = 24;
constexpr size_t kPacketSize = 32;
constexpr size_t kFrameLinesize = 64;
constexpr size_t kFrameExtendedData = 96;
constexpr size_t kFrameWidth = 104;
constexpr size_t kFrameHeight = 108;
constexpr size_t kFrameSamples = 112;
constexpr size_t kFrameFormat = 116;
constexpr size_t kFramePts = 136;
constexpr size_t kChannelsCount = 4;
constexpr size_t kChannelsMask = 8;

template <typename T>
T& Field(void* object, size_t offset) {
  return *UNSAFE_BUFFERS(
      reinterpret_cast<T*>(static_cast<uint8_t*>(object) + offset));
}

template <typename T>
T Read(const void* object, size_t offset) {
  return *UNSAFE_BUFFERS(
      reinterpret_cast<const T*>(static_cast<const uint8_t*>(object) + offset));
}

struct Library {
  // libavcodec's, and libavutil's, which it brings.
  unsigned (*avcodec_version)();
  const AVCodec* (*avcodec_find_decoder_by_name)(const char*);
  AVCodecContext* (*avcodec_alloc_context3)(const AVCodec*);
  void (*avcodec_free_context)(AVCodecContext**);
  int (*avcodec_open2)(AVCodecContext*, const AVCodec*, AVDictionary**);
  int (*avcodec_send_packet)(AVCodecContext*, const AVPacket*);
  int (*avcodec_receive_frame)(AVCodecContext*, AVFrame*);
  void (*avcodec_flush_buffers)(AVCodecContext*);
  AVPacket* (*av_packet_alloc)();
  void (*av_packet_free)(AVPacket**);
  AVFrame* (*av_frame_alloc)();
  void (*av_frame_free)(AVFrame**);
  void* (*av_mallocz)(size_t);
  int (*av_opt_set)(void*, const char*, const char*, int);
  int (*av_opt_set_int)(void*, const char*, int64_t, int);
  const char* (*av_get_pix_fmt_name)(int);
  const char* (*av_get_sample_fmt_name)(int);
  void (*av_log_set_level)(int);
  int (*av_get_cpu_flags)();

  Layout layout;

  // Stays loaded, even if it's no use.
  bool Load(const std::string& path) {
    // All of it now, as what's missing would otherwise end a renderer later.
    void* library = dlopen(path.c_str(), RTLD_NOW | RTLD_LOCAL);
    if (!library) {
      return false;
    }
    bool complete = true;
    auto find = [&](auto& function, const char* name) {
      function = reinterpret_cast<std::decay_t<decltype(function)>>(
          dlsym(library, name));
      complete &= function != nullptr;
    };
#define FIND(name) find(name, #name)
    FIND(avcodec_version);
    FIND(avcodec_find_decoder_by_name);
    FIND(avcodec_alloc_context3);
    FIND(avcodec_free_context);
    FIND(avcodec_open2);
    FIND(avcodec_send_packet);
    FIND(avcodec_receive_frame);
    FIND(avcodec_flush_buffers);
    FIND(av_packet_alloc);
    FIND(av_packet_free);
    FIND(av_frame_alloc);
    FIND(av_frame_free);
    FIND(av_mallocz);
    FIND(av_opt_set);
    FIND(av_opt_set_int);
    FIND(av_get_pix_fmt_name);
    FIND(av_get_sample_fmt_name);
    FIND(av_log_set_level);
    FIND(av_get_cpu_flags);
#undef FIND
    if (!complete || !FindLayout()) {
      LOG(ERROR) << "fiber: " << path << " isn't an ffmpeg that Fiber knows";
      return false;
    }
    av_log_set_level(kLogQuiet);
    // Kept from now on. Finding them may read files.
    av_get_cpu_flags();
    return true;
  }

  const AVCodec* Decoder(SystemCodec codec) const {
    for (const char* name : NamesOf(codec)) {
      if (const AVCodec* found = avcodec_find_decoder_by_name(name)) {
        return found;
      }
    }
    return nullptr;
  }

 private:
  static std::initializer_list<const char*> NamesOf(SystemCodec codec) {
    // The second is all that some distributions have, for the patents.
    static constexpr std::initializer_list<const char*> kH264 = {"h264",
                                                                 "libopenh264"};
    static constexpr std::initializer_list<const char*> kHevc = {"hevc"};
    static constexpr std::initializer_list<const char*> kAac = {"aac",
                                                                "libfdk_aac"};
    switch (codec) {
      case SystemCodec::kH264:
        return kH264;
      case SystemCodec::kHevc:
        return kHevc;
      case SystemCodec::kAac:
        return kAac;
    }
  }

  // Checked against what a new frame has in it, in case the library was built
  // with other structs.
  bool FindLayout() {
    const int version = avcodec_version() >> 16;
    const Layout* found =
        std::ranges::find(kLayouts, version, &Layout::version);
    if (found == std::ranges::end(kLayouts)) {
      return false;
    }
    layout = *found;
    AVFrame* frame = av_frame_alloc();
    if (!frame) {
      return false;
    }
    using Ratio = SystemFfmpegFrame::Ratio;
    using Color = SystemFfmpegFrame::Color;
    const Ratio ratio = Read<Ratio>(frame, layout.frame_aspect_ratio);
    const Color color = Read<Color>(frame, layout.frame_color);
    const bool fits =
        Read<int64_t>(frame, kFramePts) ==
            std::numeric_limits<int64_t>::min() &&
        Read<int>(frame, kFrameFormat) == -1 && ratio.num == 0 &&
        ratio.den == 1 && color.range == 0 && color.primaries == 2 &&
        color.transfer == 2 && color.matrix == 2 &&
        Read<int>(frame, layout.frame_sample_rate) == 0 &&
        Read<int>(frame, layout.frame_channels + kChannelsCount) == 0;
    av_frame_free(&frame);
    return fits;
  }
};

bool g_tried = false;

std::optional<Library>& Loaded() {
  static std::optional<Library> library;
  return library;
}

const Library& Lib() {
  return *Loaded();
}

}  // namespace

void PreloadSystemFfmpeg() {
  if (std::exchange(g_tried, true)) {
    return;
  }
  Library library;
  auto load = [&](const std::string& path) {
    if (library.Load(path)) {
      Loaded() = library;
    }
    return Loaded().has_value();
  };
  if (const char* path = getenv(kPathVariable)) {
    load(path);
    return;
  }
  for (const Layout& layout : kLayouts) {
    if (load("libavcodec.so." + base::NumberToString(layout.version))) {
      return;
    }
  }
  VLOG(1) << "fiber: no ffmpeg for H.264, HEVC and AAC";
}

bool SystemFfmpegDecodes(SystemCodec codec) {
  return !g_tried || (Loaded() && Lib().Decoder(codec));
}

SystemFfmpegFrame::SystemFfmpegFrame(AVFrame* frame) : frame_(frame) {}

SystemFfmpegFrame::SystemFfmpegFrame(SystemFfmpegFrame&& other)
    : frame_(std::exchange(other.frame_, nullptr)) {}

SystemFfmpegFrame::~SystemFfmpegFrame() {
  if (frame_) {
    AVFrame* frame = frame_.ExtractAsDangling();
    Lib().av_frame_free(&frame);
  }
}

base::span<const uint8_t> SystemFfmpegFrame::plane(size_t index,
                                                   size_t size) const {
  // The same as the frame's own array of them, but for audio with more than 8.
  const uint8_t* const* planes =
      Read<const uint8_t* const*>(frame_.get(), kFrameExtendedData);
  // SAFETY: ffmpeg allocates planes for the frame's format and size, which the
  // caller works `size` out from.
  return UNSAFE_BUFFERS(base::span(planes[index], size));
}

std::string_view SystemFfmpegFrame::pixel_format() const {
  const char* name =
      Lib().av_get_pix_fmt_name(Read<int>(frame_.get(), kFrameFormat));
  return name ? name : std::string_view();
}

int SystemFfmpegFrame::width() const {
  return Read<int>(frame_.get(), kFrameWidth);
}

int SystemFfmpegFrame::height() const {
  return Read<int>(frame_.get(), kFrameHeight);
}

size_t SystemFfmpegFrame::stride(size_t plane) const {
  return base::checked_cast<size_t>(
      Read<int>(frame_.get(), kFrameLinesize + plane * sizeof(int)));
}

int64_t SystemFfmpegFrame::pts() const {
  return Read<int64_t>(frame_.get(), kFramePts);
}

SystemFfmpegFrame::Color SystemFfmpegFrame::color() const {
  return Read<Color>(frame_.get(), Lib().layout.frame_color);
}

SystemFfmpegFrame::Ratio SystemFfmpegFrame::pixel_aspect_ratio() const {
  return Read<Ratio>(frame_.get(), Lib().layout.frame_aspect_ratio);
}

std::string_view SystemFfmpegFrame::sample_format() const {
  const char* name =
      Lib().av_get_sample_fmt_name(Read<int>(frame_.get(), kFrameFormat));
  return name ? name : std::string_view();
}

int SystemFfmpegFrame::sample_rate() const {
  return Read<int>(frame_.get(), Lib().layout.frame_sample_rate);
}

int SystemFfmpegFrame::samples() const {
  return Read<int>(frame_.get(), kFrameSamples);
}

int SystemFfmpegFrame::channels() const {
  return Read<int>(frame_.get(), Lib().layout.frame_channels + kChannelsCount);
}

uint64_t SystemFfmpegFrame::channel_mask() const {
  constexpr int kNative = 1;  // AV_CHANNEL_ORDER_NATIVE
  const size_t channels = Lib().layout.frame_channels;
  return Read<int>(frame_.get(), channels) == kNative
             ? Read<uint64_t>(frame_.get(), channels + kChannelsMask)
             : 0;
}

// static
std::unique_ptr<SystemFfmpegDecoder> SystemFfmpegDecoder::Create(
    SystemCodec codec,
    const Options& options) {
  const AVCodec* decoder = Loaded() ? Lib().Decoder(codec) : nullptr;
  if (!decoder) {
    return nullptr;
  }
  AVCodecContext* context = Lib().avcodec_alloc_context3(decoder);
  if (!context) {
    return nullptr;
  }
  std::unique_ptr<SystemFfmpegDecoder> result(new SystemFfmpegDecoder(context));
  if (!options.extra_data.empty()) {
    const size_t size = options.extra_data.size();
    void* copy = Lib().av_mallocz(size + kInputPadding);
    if (!copy) {
      return nullptr;
    }
    // SAFETY: It was just allocated with more than that.
    UNSAFE_BUFFERS(base::span(static_cast<uint8_t*>(copy), size))
        .copy_from(options.extra_data);
    const size_t extradata = Lib().layout.context_extradata;
    Field<void*>(context, extradata) = copy;
    Field<int>(context, extradata + kContextExtradataSize) =
        base::checked_cast<int>(size);
  }
  if (codec == SystemCodec::kAac) {
    Lib().av_opt_set_int(context, "ar", options.sample_rate, 0);
  } else {
    Lib().av_opt_set_int(context, "threads", options.threads, 0);
    // A frame on each thread delays them by as many.
    Lib().av_opt_set(context, "thread_type",
                     options.low_delay ? "slice" : "frame+slice", 0);
    if (codec == SystemCodec::kH264) {
      // Where it doesn't say how far its frames are out of order, holds them as
      // long as its level allows. Otherwise ffmpeg guesses, and drops frames as
      // it finds that it was wrong.
      Lib().av_opt_set_int(context, "strict", options.low_delay ? 0 : 1, 0);
    }
  }
  if (Lib().avcodec_open2(context, decoder, nullptr) < 0) {
    return nullptr;
  }
  return result;
}

SystemFfmpegDecoder::SystemFfmpegDecoder(AVCodecContext* context)
    : context_(context) {}

SystemFfmpegDecoder::~SystemFfmpegDecoder() {
  AVCodecContext* context = context_.ExtractAsDangling();
  Lib().avcodec_free_context(&context);
}

SystemFfmpegDecoder::Status SystemFfmpegDecoder::Decode(
    base::span<const uint8_t> data,
    int64_t pts,
    base::FunctionRef<bool(SystemFfmpegFrame)> on_frame) {
  AVPacket* packet = Lib().av_packet_alloc();
  if (!packet) {
    return Status::kFailed;
  }
  absl::Cleanup free_packet = [&] { Lib().av_packet_free(&packet); };
  if (!data.empty()) {
    Field<int64_t>(packet, kPacketPts) = pts;
    // It copies this, as the packet doesn't say who owns it.
    Field<const uint8_t*>(packet, kPacketData) = data.data();
    Field<int>(packet, kPacketSize) = base::checked_cast<int>(data.size());
  }

  for (bool sent = false, drained = false; !sent || !drained;) {
    if (!sent) {
      const int error = Lib().avcodec_send_packet(context_, packet);
      sent = error != kErrorAgain;
      if (error < 0 && sent && error != kErrorEndOfFile) {
        return Status::kFailed;
      }
    }
    AVFrame* frame = Lib().av_frame_alloc();
    if (!frame) {
      return Status::kFailed;
    }
    SystemFfmpegFrame owned(frame);
    const int error = Lib().avcodec_receive_frame(context_, frame);
    drained = error == kErrorAgain || error == kErrorEndOfFile;
    if (error >= 0) {
      if (!on_frame(std::move(owned))) {
        return Status::kFailed;
      }
    } else if (!drained) {
      return Status::kDamaged;
    }
  }
  return Status::kOk;
}

void SystemFfmpegDecoder::Flush() {
  Lib().avcodec_flush_buffers(context_);
}

}  // namespace fiber
