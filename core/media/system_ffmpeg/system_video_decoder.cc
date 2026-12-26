#include "fiber/media/system_ffmpeg/system_video_decoder.h"

#include <string_view>
#include <utility>

#include "base/containers/fixed_flat_map.h"
#include "base/functional/bind.h"
#include "base/functional/callback_helpers.h"
#include "base/task/bind_post_task.h"
#include "base/task/sequenced_task_runner.h"
#include "media/base/decoder_buffer.h"
#include "media/base/media_log.h"
#include "media/base/video_aspect_ratio.h"
#include "media/base/video_color_space.h"
#include "media/base/video_frame.h"
#include "media/base/video_util.h"
#include "ui/gfx/color_space.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/size.h"

namespace fiber {

namespace {

using media::DecoderStatus;
using media::VideoFrame;

media::VideoPixelFormat PixelFormat(std::string_view name) {
  static constexpr auto kFormats =
      base::MakeFixedFlatMap<std::string_view, media::VideoPixelFormat>({
          {"yuv420p", media::PIXEL_FORMAT_I420},
          {"yuv420p10le", media::PIXEL_FORMAT_YUV420P10},
          {"yuv422p", media::PIXEL_FORMAT_I422},
          {"yuv422p10le", media::PIXEL_FORMAT_YUV422P10},
          {"yuv444p", media::PIXEL_FORMAT_I444},
          {"yuv444p10le", media::PIXEL_FORMAT_YUV444P10},
          {"yuva420p", media::PIXEL_FORMAT_I420A},
          {"yuva420p10le", media::PIXEL_FORMAT_YUV420AP10},
          // Those in the whole range, which the frame's color says too.
          {"yuvj420p", media::PIXEL_FORMAT_I420},
          {"yuvj422p", media::PIXEL_FORMAT_I422},
          {"yuvj444p", media::PIXEL_FORMAT_I444},
      });
  auto format = kFormats.find(name);
  return format != kFormats.end() ? format->second
                                  : media::PIXEL_FORMAT_UNKNOWN;
}

// As media::FFmpegVideoDecoder reads it.
gfx::ColorSpace ColorSpace(const SystemFfmpegFrame::Color& color,
                           media::VideoPixelFormat format) {
  constexpr int kWholeRange = 2;
  constexpr int kUnspecified = 2;
  constexpr int kRGB = 0;
  if (color.matrix == kRGB && media::VideoPixelFormatToChromaSampling(format) !=
                                  media::VideoChromaSampling::k444) {
    // Mislabeled, as RGB is only ever 4:4:4 (crbug.com/1067377).
    return gfx::ColorSpace::CreateREC709();
  }
  if (color.primaries != kUnspecified || color.transfer != kUnspecified ||
      color.matrix != kUnspecified) {
    return media::VideoColorSpace(color.primaries, color.transfer, color.matrix,
                                  color.range == kWholeRange
                                      ? gfx::ColorSpace::RangeID::FULL
                                      : gfx::ColorSpace::RangeID::LIMITED)
        .ToGfxColorSpace();
  }
  return color.range == kWholeRange ? gfx::ColorSpace::CreateJpeg()
                                    : gfx::ColorSpace();
}

int Threads(const gfx::Size& size) {
  // 3 for 1080p, and more or fewer by how many pixels there are.
  return media::VideoDecoder::GetRecommendedThreadCount(
      static_cast<int64_t>(size.width()) * size.height() * 3 / (1920 * 1080));
}

}  // namespace

SystemVideoDecoder::SystemVideoDecoder(
    std::unique_ptr<media::MediaLog> media_log)
    : media_log_(std::move(media_log)) {
  DETACH_FROM_SEQUENCE(sequence_checker_);
}

SystemVideoDecoder::~SystemVideoDecoder() {
  DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_);
}

media::VideoDecoderType SystemVideoDecoder::GetDecoderType() const {
  return media::VideoDecoderType::kFFmpeg;
}

void SystemVideoDecoder::Initialize(const media::VideoDecoderConfig& config,
                                    bool low_delay,
                                    media::CdmContext* cdm_context,
                                    InitCB init_cb,
                                    const OutputCB& output_cb,
                                    const media::WaitingCB& waiting_cb) {
  DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_);
  init_cb = base::BindPostTaskToCurrentDefault(std::move(init_cb));
  decoder_.reset();
  failed_ = false;
  ended_ = false;
  if (config.is_encrypted()) {
    std::move(init_cb).Run(DecoderStatus::Codes::kUnsupportedEncryptionMode);
    return;
  }
  const bool is_h264 = config.codec() == media::VideoCodec::kH264;
  if (is_h264 || config.codec() == media::VideoCodec::kHEVC) {
    // Baseline's frames are never out of order.
    decoder_ = SystemFfmpegDecoder::Create(
        is_h264 ? SystemCodec::kH264 : SystemCodec::kHevc,
        {.extra_data = config.extra_data(),
         .threads = Threads(config.coded_size()),
         .low_delay =
             low_delay || config.profile() == media::H264PROFILE_BASELINE});
  }
  if (!decoder_) {
    std::move(init_cb).Run(DecoderStatus::Codes::kUnsupportedConfig);
    return;
  }
  config_ = config;
  output_cb_ = output_cb;
  std::move(init_cb).Run(DecoderStatus::Codes::kOk);
}

void SystemVideoDecoder::Decode(scoped_refptr<media::DecoderBuffer> buffer,
                                DecodeCB decode_cb) {
  DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_);
  decode_cb = base::BindPostTaskToCurrentDefault(std::move(decode_cb));
  if (!failed_ && !ended_) {
    ended_ = buffer->end_of_stream();
    failed_ = decoder_->Decode(
                  ended_ ? base::span<const uint8_t>() : base::span(*buffer),
                  ended_ ? 0 : buffer->timestamp().InMicroseconds(),
                  [this](SystemFfmpegFrame frame) {
                    return OnFrame(std::move(frame));
                  }) != SystemFfmpegDecoder::Status::kOk;
    if (failed_) {
      MEDIA_LOG(ERROR, media_log_)
          << "ffmpeg couldn't decode " << buffer->AsHumanReadableString();
    }
  }
  std::move(decode_cb).Run(failed_ ? DecoderStatus::Codes::kFailed
                                   : DecoderStatus::Codes::kOk);
}

void SystemVideoDecoder::Reset(base::OnceClosure closure) {
  DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_);
  decoder_->Flush();
  failed_ = false;
  ended_ = false;
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(FROM_HERE,
                                                           std::move(closure));
}

bool SystemVideoDecoder::OnFrame(SystemFfmpegFrame frame) {
  const media::VideoPixelFormat format = PixelFormat(frame.pixel_format());
  if (format == media::PIXEL_FORMAT_UNKNOWN) {
    MEDIA_LOG(ERROR, media_log_)
        << "Unsupported pixel format: " << frame.pixel_format();
    return false;
  }
  // ffmpeg has cropped it already.
  const gfx::Size size(frame.width(), frame.height());
  const gfx::Size coded_size = VideoFrame::DetermineAlignedSize(format, size);
  auto plane = [&](size_t index) {
    return frame.plane(
        index, frame.stride(index) *
                   VideoFrame::Rows(index, format, coded_size.height()));
  };
  media::VideoAspectRatio aspect_ratio = config_.aspect_ratio();
  if (const auto ratio = frame.pixel_aspect_ratio();
      !aspect_ratio.IsValid() && ratio.num > 0) {
    aspect_ratio = media::VideoAspectRatio::PAR(ratio.num, ratio.den);
  }
  const gfx::Rect visible_rect(size);
  const gfx::Size natural_size = aspect_ratio.GetNaturalSize(visible_rect);
  const base::TimeDelta timestamp = base::Microseconds(frame.pts());
  scoped_refptr<VideoFrame> video_frame =
      media::IsOpaque(format)
          ? VideoFrame::WrapExternalYuvData(
                format, coded_size, visible_rect, natural_size, frame.stride(0),
                frame.stride(1), frame.stride(2), plane(0), plane(1), plane(2),
                timestamp)
          : VideoFrame::WrapExternalYuvaData(
                format, coded_size, visible_rect, natural_size, frame.stride(0),
                frame.stride(1), frame.stride(2), frame.stride(3), plane(0),
                plane(1), plane(2), plane(3), timestamp);
  if (!video_frame) {
    return false;
  }
  const gfx::ColorSpace color_space = ColorSpace(frame.color(), format);
  video_frame->set_color_space(
      color_space.IsValid() ? color_space
                            : config_.color_space_info().ToGfxColorSpace());
  video_frame->set_hdr_metadata(config_.hdr_metadata());
  video_frame->metadata().power_efficient = false;
  video_frame->AddDestructionObserver(
      base::DoNothingWithBoundArgs(std::move(frame)));
  output_cb_.Run(std::move(video_frame));
  return true;
}

}  // namespace fiber
