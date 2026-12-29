#ifndef FIBER_MEDIA_SYSTEM_FFMPEG_SYSTEM_VIDEO_DECODER_H_
#define FIBER_MEDIA_SYSTEM_FFMPEG_SYSTEM_VIDEO_DECODER_H_

#include <memory>

#include "base/functional/callback.h"
#include "base/sequence_checker.h"
#include "fiber/media/system_ffmpeg/system_ffmpeg.h"
#include "media/base/media_export.h"
#include "media/base/video_decoder.h"
#include "media/base/video_decoder_config.h"

namespace media {
class MediaLog;
}

namespace fiber {

// H.264 and HEVC, as media::FFmpegVideoDecoder decodes H.264 with Chrome's
// ffmpeg.
class MEDIA_EXPORT SystemVideoDecoder : public media::VideoDecoder {
 public:
  explicit SystemVideoDecoder(std::unique_ptr<media::MediaLog> media_log);
  SystemVideoDecoder(const SystemVideoDecoder&) = delete;
  SystemVideoDecoder& operator=(const SystemVideoDecoder&) = delete;
  ~SystemVideoDecoder() override;

  // media::VideoDecoder:
  media::VideoDecoderType GetDecoderType() const override;
  void Initialize(const media::VideoDecoderConfig& config,
                  bool low_delay,
                  media::CdmContext* cdm_context,
                  InitCB init_cb,
                  const OutputCB& output_cb,
                  const media::WaitingCB& waiting_cb) override;
  void Decode(scoped_refptr<media::DecoderBuffer> buffer,
              DecodeCB decode_cb) override;
  void Reset(base::OnceClosure closure) override;

 private:
  bool OnFrame(SystemFfmpegFrame frame);

  SEQUENCE_CHECKER(sequence_checker_);

  const std::unique_ptr<media::MediaLog> media_log_;
  media::VideoDecoderConfig config_;
  OutputCB output_cb_;
  std::unique_ptr<SystemFfmpegDecoder> decoder_;
  // Until a reset.
  bool failed_ = false;
  bool ended_ = false;
};

}  // namespace fiber

#endif  // FIBER_MEDIA_SYSTEM_FFMPEG_SYSTEM_VIDEO_DECODER_H_
