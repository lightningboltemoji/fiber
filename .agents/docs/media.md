# Media

Fiber plays H.264, HEVC and AAC with the system doing the codec work: VideoToolbox and AudioToolbox on the Mac, and on Linux the ffmpeg that's installed. Fiber ships no code of its own that implements a patent-pool codec's decoding or encoding process; its code parses containers, parameter sets and headers and passes data through, as Firefox does. Everything else (VP8, VP9, AV1, Opus, Vorbis, FLAC, MP3) is Chromium's, as in Chrome.

Against a plain `proprietary_codecs` Chromium build, on the Mac:

| Chromium's | In Fiber |
| --- | --- |
| ffmpeg's H.264 and AAC decoders (Chrome's ffmpeg) | Chromium's ffmpeg (`core/build/args_shared.gni`), plus its ADTS demuxer and AAC header parser |
| OpenH264, WebRTC's software H.264 | off (`media_use_openh264 = false`) |
| `H264Decoder` and `H265Decoder`, which run each standard's decoded picture buffer before VideoToolbox decodes | `video/`'s passthrough decoders |
| AudioToolbox for xHE-AAC only | AudioToolbox for all AAC: playback, WebCodecs and Web Audio |

Nothing reaches what's left of those, so none of it is in the binary: `make size`'s linker map (`size/link.map` in the out directory) has nothing of `media::H264Decoder`, `media::H265Decoder`, their DPB and POC code or the two accelerators, and ffmpeg compiles no H.264, HEVC or AAC decoding.

The next three sections are the Mac's.

## Video

`VideoToolboxVideoDecoder` (GPU process) keeps its session, converter and output queue, and drives `fiber::CreateVideoToolboxDecoder()` in place of `H264Decoder`/`H265Decoder`. `PassthroughDecoder` takes one Annex B frame per buffer, as Chromium's demuxers, WebCodecs and WebRTC deliver them: the codec's parser tracks parameter sets and reads the SPS, a new SPS or a parameter set change at a keyframe makes a new format description, and the frame's slices go to VideoToolbox as one sample.

- **Output order is timestamp order**, not picture order count: frames are held back until more are pending than the SPS says can be reordered. That keeps the decoded picture buffer process out of Fiber. The cost: a stream whose timestamps are wrong (duplicated, or in decoding order, as ffmpeg's HLS fMP4 muxer writes when stream-copying B-frames) comes out in their order, as in Firefox.
- **What VideoToolbox takes.** Chromium sends the H.264 its hardware path can't decode (interlaced, High 10, 4:2:2, 4:4:4, tiny frames) to ffmpeg. Fiber treats H.264 as Chromium treats HEVC: VideoToolbox's own software decoder takes what the hardware refuses, and the decoder offers Baseline to High 4:4:4 from 16×16. WebCodecs' routing of those to a software decoder is patched out where the build has none.
- **HEVC with alpha** goes through with its auxiliary layer, since VideoToolbox can't decode the base layer without it. Frames keep the alpha only where the container says the video has it (never in WebCodecs, as in Chromium).

## AAC

`AudioToolboxAudioDecoder` (GPU process) takes all AAC.

- AudioToolbox is given the AudioSpecificConfig as `DecoderAudioSpecificConfig()` rewrites it and decodes the richest layer listed. ADTS never signals SBR, so HE-AAC in MPEG-2 TS, HLS and radio arrives as AAC-LC; where a config's core runs at 24 kHz or less, the rewrite signals SBR (and PS for mono), and AudioToolbox decodes those layers if they're there and upsamples the core if not.
- ADTS headers are stripped before AudioToolbox sees a frame; AAC with no config (WebCodecs without a description) is ADTS, configured from its first header.
- AudioToolbox leaves the SBR decoder's delay out of a stream's first output while the stream's trims assume it's there, so the decoder puts it back as silence for `AudioDiscardHelper` to drop.
- The renderer corrects the config ffmpeg reads (`ffmpeg_common.cc`, with `DecodedAacFormat()`); without it `src=` playback of HE-AAC in ADTS fails and Web Audio can't size its buffer.
- Chromium's ffmpeg leaves out the ADTS demuxer and AAC header parser, which only frame the stream. Fiber adds them (patches to the nested `third_party/ffmpeg`), without the decoder, for `<audio src="….aac">` and Web Audio's `.aac`.

## Web Audio and WebRTC

- `decodeAudioData` decodes in the renderer, where AudioToolbox can't run in the sandbox. For AAC the reader gets `GpuAudioDecoder`, a `MojoAudioDecoder` reached through the process's `InterfaceFactory` as WebCodecs' is. Only initialization, a reset and the final flush wait for the GPU process, so the round trips overlap demuxing; the decode task may block, which threads with a task runner of their own, like the main thread, never do.
- With no software H.264, Chromium wouldn't offer VideoToolbox's H.264 encoder to WebRTC, and its decoder adapter would fall back to software for small streams. Fiber treats H.264 as Chromium treats HEVC there: hardware only, no fallback. VideoToolbox's Baseline is Constrained Baseline, which is what WebRTC endpoints ask for.

## Linux

`SystemVideoDecoder` and `SystemAudioDecoder` (`system_ffmpeg/`) are Chromium's ffmpeg decoders over the system's libavcodec rather than a built-in one. They're last in the renderer's list (`DefaultDecoderFactory`), so they cover `<video>`, MSE, HLS and WebCodecs, and `CreateWebAudioDecoder()` covers `decodeAudioData`. With no ffmpeg, `supported_types.cc` says none of the codecs is supported, and sites that have another send that.

- **Loading.** They decode in the renderer, whose sandbox can't open files, so libavcodec is loaded in the zygote renderers are forked from. `FIBER_LIBAVCODEC=<path>` names another.
- **Versions.** It's found by its soname, newest first. What Fiber reads of ffmpeg's structs moves only between major versions, so `system_ffmpeg.cc` has a row of offsets for each it knows, 6 to 9, and checks the row against a new frame before trusting it. For a new one, `system_ffmpeg/layout.sh n10.0` prints the row. No other file knows of ffmpeg's structs.
- **AAC's** config and demuxer are as on the Mac, for the same reasons. HE-AAC comes out 962 frames late, which `SystemAudioDecoder` drops from the start; ffmpeg can't be asked for the last 962 it holds back, so a stream without padding loses them.
- **Frame order** is ffmpeg's, not by timestamp. Where the stream doesn't say how far frames are out of order, `strict` has ffmpeg wait as long as its level allows rather than guess, which drops frames.
- **No hardware decoding of H.264 or HEVC.** Chromium's goes through `H264Decoder` and `H265Decoder`, so the VA-API patches leave both out, of encoding too; VP9 and AV1 still use it. ffmpeg could decode with VA-API itself, but not from a renderer's sandbox. `nm -C chrome` has neither class.
- HEVC's profiles are Main and Main 10, its alpha is see-through only from ffmpeg 9, and neither H.264 nor HEVC is in WebRTC.

## Known differences from Chrome

- Wrong timestamps order frames wrongly on the Mac (above).
- Interlaced H.264 on the Mac is VideoToolbox's decode, not ffmpeg's, and the two differ on the odd frame.
- Routed into Web Audio, HE-AAC in ADTS over MSE or HLS plays at the core's rate and loses the SBR band, in Chrome too.
- HE-AAC decoded from a seek point matches a decode from the start to about -80 dB: SBR's noise depends on where decoding started, in any decoder.
