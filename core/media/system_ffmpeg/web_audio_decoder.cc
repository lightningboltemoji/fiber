#include "fiber/media/hooks/web_audio_decoder.h"

#include "base/no_destructor.h"
#include "fiber/media/system_ffmpeg/system_audio_decoder.h"
#include "media/base/audio_decoder_config.h"
#include "media/base/media_util.h"

namespace fiber {

std::unique_ptr<media::AudioDecoder> CreateWebAudioDecoder(
    const media::AudioDecoderConfig& config) {
  if (config.codec() != media::AudioCodec::kAAC) {
    return nullptr;
  }
  static base::NoDestructor<media::NullMediaLog> media_log;
  return std::make_unique<SystemAudioDecoder>(media_log.get(),
                                              /*async=*/false);
}

}  // namespace fiber
