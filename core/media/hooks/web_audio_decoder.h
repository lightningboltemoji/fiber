#ifndef FIBER_MEDIA_HOOKS_WEB_AUDIO_DECODER_H_
#define FIBER_MEDIA_HOOKS_WEB_AUDIO_DECODER_H_

#include <memory>

namespace media {
class AudioDecoder;
class AudioDecoderConfig;
}  // namespace media

// Fiber decodes AAC for Web Audio's decodeAudioData as media playback does:
// with AudioToolbox, in the GPU process, or on Linux with the system's ffmpeg.
namespace fiber {

// The decoder media::AudioFileReader uses for `config` ahead of its ffmpeg's,
// for AAC. Null for anything else, or on a thread that can't wait on the GPU
// process where that's what decodes it (see
// fiber/media/web_audio/gpu_audio_decoder.h). DecodeAudioFileData() (content's
// audio_decoder.cc) gives it to the reader.
std::unique_ptr<media::AudioDecoder> CreateWebAudioDecoder(
    const media::AudioDecoderConfig& config);

}  // namespace fiber

#endif  // FIBER_MEDIA_HOOKS_WEB_AUDIO_DECODER_H_
