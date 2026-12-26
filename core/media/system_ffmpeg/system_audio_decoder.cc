#include "fiber/media/system_ffmpeg/system_audio_decoder.h"

#include <string_view>
#include <utility>
#include <vector>

#include "base/containers/fixed_flat_map.h"
#include "base/task/bind_post_task.h"
#include "fiber/media/aac/audio_specific_config.h"
#include "media/base/audio_buffer.h"
#include "media/base/audio_discard_helper.h"
#include "media/base/audio_timestamp_helper.h"
#include "media/base/channel_layout.h"
#include "media/base/decoder_buffer.h"
#include "media/base/limits.h"
#include "media/base/media_log.h"
#include "media/ffmpeg/ffmpeg_common.h"

namespace fiber {

namespace {

using media::DecoderStatus;

// The most samples in a frame of AAC without SBR, and how late SBR's come out,
// which AudioToolbox corrects too.
constexpr int kCoreFrames = 1024;
constexpr int kSbrDelay = 962;

media::SampleFormat SampleFormat(std::string_view name) {
  static constexpr auto kFormats =
      base::MakeFixedFlatMap<std::string_view, media::SampleFormat>({
          {"flt", media::kSampleFormatF32},
          {"fltp", media::kSampleFormatPlanarF32},
          {"s16", media::kSampleFormatS16},
          {"s16p", media::kSampleFormatPlanarS16},
      });
  auto format = kFormats.find(name);
  return format != kFormats.end() ? format->second
                                  : media::kUnknownSampleFormat;
}

media::ChannelLayout ChannelLayout(const SystemFfmpegFrame& audio) {
  AVChannelLayout layout = {.order = AV_CHANNEL_ORDER_NATIVE,
                            .nb_channels = audio.channels()};
  layout.u.mask = audio.channel_mask();
  const media::ChannelLayout known =
      layout.u.mask ? media::ChannelLayoutToChromeChannelLayout(layout)
                    : media::CHANNEL_LAYOUT_UNSUPPORTED;
  return known != media::CHANNEL_LAYOUT_UNSUPPORTED
             ? known
             : media::GuessChannelLayout(audio.channels());
}

}  // namespace

SystemAudioDecoder::SystemAudioDecoder(media::MediaLog* media_log, bool async)
    : media_log_(media_log),
      async_(async),
      pool_(base::MakeRefCounted<media::AudioBufferMemoryPool>()) {
  DETACH_FROM_SEQUENCE(sequence_checker_);
}

SystemAudioDecoder::~SystemAudioDecoder() {
  DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_);
}

media::AudioDecoderType SystemAudioDecoder::GetDecoderType() const {
  return media::AudioDecoderType::kFFmpeg;
}

template <typename Callback>
Callback SystemAudioDecoder::Bind(Callback callback) const {
  return async_ ? base::BindPostTaskToCurrentDefault(std::move(callback))
                : std::move(callback);
}

void SystemAudioDecoder::Initialize(const media::AudioDecoderConfig& config,
                                    media::CdmContext* cdm_context,
                                    InitCB init_cb,
                                    const OutputCB& output_cb,
                                    const media::WaitingCB& waiting_cb) {
  DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_);
  init_cb = Bind(std::move(init_cb));
  decoder_.reset();
  failed_ = false;
  ended_ = false;
  if (config.is_encrypted()) {
    std::move(init_cb).Run(DecoderStatus::Codes::kUnsupportedEncryptionMode);
    return;
  }
  if (config.codec() == media::AudioCodec::kAAC &&
      config.profile() != media::AudioCodecProfile::kXHE_AAC) {
    const std::vector<uint8_t> extra_data =
        DecoderAudioSpecificConfig(config.extra_data());
    decoder_ = SystemFfmpegDecoder::Create(
        SystemCodec::kAac,
        {.extra_data = extra_data, .sample_rate = config.samples_per_second()});
  }
  if (!decoder_) {
    std::move(init_cb).Run(DecoderStatus::Codes::kUnsupportedConfig);
    return;
  }
  config_ = config;
  output_cb_ = Bind(output_cb);
  ResetTimestamps(config.samples_per_second(), 0);
  sample_rate_ = 0;
  std::move(init_cb).Run(DecoderStatus::Codes::kOk);
}

void SystemAudioDecoder::Decode(scoped_refptr<media::DecoderBuffer> buffer,
                                DecodeCB decode_cb) {
  DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_);
  decode_cb = Bind(std::move(decode_cb));
  if (failed_ || ended_) {
    std::move(decode_cb).Run(failed_ ? DecoderStatus::Codes::kFailed
                                     : DecoderStatus::Codes::kOk);
    return;
  }
  ended_ = buffer->end_of_stream();
  if (!ended_ && buffer->timestamp() == media::kNoTimestamp) {
    failed_ = true;
    std::move(decode_cb).Run(DecoderStatus::Codes::kFailed);
    return;
  }
  bool had_audio = false;
  const auto status = decoder_->Decode(
      ended_ ? base::span<const uint8_t>() : base::span(*buffer),
      ended_ ? 0 : buffer->timestamp().InMicroseconds(),
      [&](SystemFfmpegFrame audio) {
        had_audio = true;
        return OnAudio(*buffer, std::move(audio));
      });
  failed_ = status == SystemFfmpegDecoder::Status::kFailed;
  if (status != SystemFfmpegDecoder::Status::kOk) {
    MEDIA_LOG(DEBUG, media_log_)
        << "ffmpeg couldn't decode " << buffer->AsHumanReadableString();
  }
  if (!failed_ && !had_audio && !ended_) {
    // It may say what to discard of the audio that comes next.
    discard_helper_->ProcessBuffers(
        media::AudioDiscardHelper::TimeInfo::FromBuffer(*buffer), nullptr);
  }
  std::move(decode_cb).Run(failed_ ? DecoderStatus::Codes::kFailed
                                   : DecoderStatus::Codes::kOk);
}

void SystemAudioDecoder::Reset(base::OnceClosure closure) {
  DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_);
  decoder_->Flush();
  failed_ = false;
  ended_ = false;
  ResetTimestamps(config_.samples_per_second(), 0);
  sample_rate_ = 0;
  Bind(std::move(closure)).Run();
}

bool SystemAudioDecoder::OnAudio(const media::DecoderBuffer& buffer,
                                 SystemFfmpegFrame audio) {
  const media::SampleFormat format = SampleFormat(audio.sample_format());
  const int channels = audio.channels();
  const int samples = audio.samples();
  const int sample_rate = audio.sample_rate();
  if (format == media::kUnknownSampleFormat || channels <= 0 ||
      channels > media::limits::kMaxChannels || samples <= 0 ||
      sample_rate < media::limits::kMinSampleRate ||
      sample_rate > media::limits::kMaxSampleRate) {
    MEDIA_LOG(ERROR, media_log_)
        << "Unsupported audio: " << audio.sample_format() << ", " << channels
        << " channels at " << sample_rate << " Hz";
    return false;
  }
  auto time_info = media::AudioDiscardHelper::TimeInfo::FromBuffer(buffer);
  if (sample_rate != sample_rate_) {
    // SBR, whose frames are twice as long, comes out late.
    const int delay = samples > kCoreFrames ? kSbrDelay : 0;
    ResetTimestamps(sample_rate, delay);
    if (time_info.timestamp.is_negative()) {
      // The helper takes what it drops before zero for time, which this isn't.
      time_info.timestamp -=
          media::AudioTimestampHelper::FramesToTime(delay, sample_rate);
    }
  }
  const bool planar = media::IsPlanar(format);
  const size_t plane_size = static_cast<size_t>(samples) *
                            media::SampleFormatToBytesPerChannel(format) *
                            (planar ? 1 : channels);
  std::vector<base::span<const uint8_t>> planes;
  for (int i = 0; i < (planar ? channels : 1); ++i) {
    planes.push_back(audio.plane(i, plane_size));
  }
  const media::ChannelLayout layout =
      config_.channel_layout() == media::CHANNEL_LAYOUT_DISCRETE
          ? media::CHANNEL_LAYOUT_DISCRETE
          : ChannelLayout(audio);
  scoped_refptr<media::AudioBuffer> output = media::AudioBuffer::CopyFrom(
      format, layout, channels, sample_rate, samples, planes,
      buffer.end_of_stream() ? base::TimeDelta() : buffer.timestamp(), pool_);
  if (discard_helper_->ProcessBuffers(time_info, output.get())) {
    output_cb_.Run(std::move(output));
  }
  return true;
}

void SystemAudioDecoder::ResetTimestamps(int sample_rate, int decoder_delay) {
  sample_rate_ = sample_rate;
  const int delay = config_.codec_delay() + decoder_delay;
  discard_helper_ = std::make_unique<media::AudioDiscardHelper>(
      sample_rate, delay, /*delayed_discard=*/false);
  discard_helper_->Reset(delay);
}

}  // namespace fiber
