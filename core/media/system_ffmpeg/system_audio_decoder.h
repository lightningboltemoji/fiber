#ifndef FIBER_MEDIA_SYSTEM_FFMPEG_SYSTEM_AUDIO_DECODER_H_
#define FIBER_MEDIA_SYSTEM_FFMPEG_SYSTEM_AUDIO_DECODER_H_

#include <memory>

#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/scoped_refptr.h"
#include "base/sequence_checker.h"
#include "fiber/media/system_ffmpeg/system_ffmpeg.h"
#include "media/base/audio_decoder.h"
#include "media/base/audio_decoder_config.h"
#include "media/base/media_export.h"

namespace media {
class AudioBufferMemoryPool;
class AudioDiscardHelper;
class MediaLog;
}  // namespace media

namespace fiber {

// AAC, as media::FFmpegAudioDecoder decodes it with Chrome's ffmpeg.
class MEDIA_EXPORT SystemAudioDecoder : public media::AudioDecoder {
 public:
  // One that isn't `async` runs each callback before the call it's from
  // returns, as media::AudioFileReader has to have it.
  SystemAudioDecoder(media::MediaLog* media_log, bool async);
  SystemAudioDecoder(const SystemAudioDecoder&) = delete;
  SystemAudioDecoder& operator=(const SystemAudioDecoder&) = delete;
  ~SystemAudioDecoder() override;

  // media::AudioDecoder:
  media::AudioDecoderType GetDecoderType() const override;
  void Initialize(const media::AudioDecoderConfig& config,
                  media::CdmContext* cdm_context,
                  InitCB init_cb,
                  const OutputCB& output_cb,
                  const media::WaitingCB& waiting_cb) override;
  void Decode(scoped_refptr<media::DecoderBuffer> buffer,
              DecodeCB decode_cb) override;
  void Reset(base::OnceClosure closure) override;

 private:
  template <typename Callback>
  Callback Bind(Callback callback) const;
  bool OnAudio(const media::DecoderBuffer& buffer, SystemFfmpegFrame audio);
  void ResetTimestamps(int sample_rate, int decoder_delay);

  SEQUENCE_CHECKER(sequence_checker_);

  const raw_ptr<media::MediaLog> media_log_;
  const bool async_;
  const scoped_refptr<media::AudioBufferMemoryPool> pool_;
  media::AudioDecoderConfig config_;
  OutputCB output_cb_;
  std::unique_ptr<SystemFfmpegDecoder> decoder_;
  std::unique_ptr<media::AudioDiscardHelper> discard_helper_;
  // What the audio is at, which may not be what the config says. 0 until the
  // first of it, or of what's next after a reset.
  int sample_rate_ = 0;
  // Until a reset.
  bool failed_ = false;
  bool ended_ = false;
};

}  // namespace fiber

#endif  // FIBER_MEDIA_SYSTEM_FFMPEG_SYSTEM_AUDIO_DECODER_H_
