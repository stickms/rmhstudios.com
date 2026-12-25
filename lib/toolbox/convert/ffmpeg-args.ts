/**
 * The ffmpeg command for each conversion (`/tools/convert`). Pure: it turns a file, a target and the settings into the
 * argument list `components/toolbox/convert/ffmpeg-engine.ts` runs in ffmpeg.wasm, plus the names of what to read back.
 * The toolbox suite tests the lists, so a change to a default shows up as a changed test rather than a changed file.
 *
 * The build is ffmpeg.wasm's single-threaded core (0.13, FFmpeg 9, no SharedArrayBuffer needed), so the encoder presets
 * lean fast: x264 `veryfast` and libvpx `realtime` by default, slower ones behind "Advanced". WebM is VP8: in this build
 * VP9 took two to four times as long and looked slightly worse at the same bitrate. There is no H.265 encoder in it, so
 * MP4, MOV and MKV are H.264. Measured on 2026-12-22, like the other notes below.
 */
import { cropFilter, type Crop } from './crop';
import { HDR_LUT_NAME, hdrCube, hdrFilters, type HdrInfo } from './hdr';
import { TARGETS, type InputKind, type TargetId } from './formats';
import type { AnimationSettings, ConvertSettings, EncoderSpeed, Quality, VideoCodec } from './settings';

export interface FfmpegPlan {
  /** The names the input files are written under, in order. */
  inputs: string[];
  /** A small text file the arguments refer to (the HDR table), written beside the inputs. */
  extra?: { name: string; text: string };
  args: string[];
  /** What the run leaves behind: one file, or a numbered sequence (`frame_00001.png`, …) to be zipped. */
  output: { kind: 'file'; name: string } | { kind: 'sequence'; prefix: string; ext: string };
  /** Seconds of the input the run covers when a trim fixes it, for the progress bar; null when it is the whole file. */
  span: number | null;
}

/** What one file asks for beyond the shared settings: the part to keep and, when fitting a size, the bitrates. */
export interface JobOptions {
  /** The part to keep, in seconds from the start; null ends mean the file's own. */
  trim?: { start: number | null; end: number | null };
  /** Cut without re-encoding: instant and lossless, but it starts at the keyframe at or before `start`. */
  fastCut?: boolean;
  /** Set by the size search (`size-target.ts`): the video and sound bitrates, in kbps, that fit the size. */
  videoKbps?: number;
  audioKbps?: number;
  /** Set by the size search for an animation: a narrower, slower, fewer-colour version. */
  animation?: Partial<AnimationSettings>;
  /** The part of the frame to keep (`crop.ts`). Ignored by a fast cut, which copies the streams as they are. */
  crop?: Crop | null;
  /** Set for an HDR file whose HDR is to go. Ignored where the streams are copied. */
  removeHdr?: HdrInfo | null;
  /** The sound comes from the second input, not the picture's own file (`buildSoundtrackPlan`), through this filter. */
  soundtrack?: { filter: string | null };
}

/** A safe extension for the name the input is written under (ffmpeg probes the content, but the name helps). */
export function inputName(ext: string): string {
  return `input.${/^[a-z0-9]{1,5}$/.test(ext) ? ext : 'bin'}`;
}

const secs = (n: number) => String(Math.round(n * 1000) / 1000);

/** `-ss` before the input (fast, frame-accurate when re-encoding) and `-t` for the length after it. */
function trimArgs(job: JobOptions): { before: string[]; after: string[]; span: number | null } {
  const start = job.trim?.start ?? null;
  const end = job.trim?.end ?? null;
  const from = start && start > 0 ? start : 0;
  const before = from > 0 ? ['-ss', secs(from)] : [];
  const span = end != null && end > from ? end - from : null;
  return { before, after: span != null ? ['-t', secs(span)] : [], span };
}

const X264_PRESET: Record<EncoderSpeed, string> = { fastest: 'ultrafast', fast: 'veryfast', medium: 'medium', slow: 'slow' };
/**
 * Realtime VP8 speeds are negative, which fixes the speed. A positive one lets libvpx retune itself from how long each
 * frame took, and in this build that doubled the time (7.1 s against 3.7 s for the same three seconds and quality).
 */
const VPX_SPEED: Record<EncoderSpeed, string[]> = {
  fastest: ['-deadline', 'realtime', '-cpu-used', '-12'],
  fast: ['-deadline', 'realtime', '-cpu-used', '-5'],
  medium: ['-deadline', 'good', '-cpu-used', '2'],
  slow: ['-deadline', 'good', '-cpu-used', '0'],
};
const CRF: Record<'h264' | 'vp8', Record<Quality, number>> = {
  h264: { small: 28, balanced: 23, high: 18 },
  vp8: { small: 30, balanced: 15, high: 6 },
};
const VP8_BITRATE: Record<Quality, string> = { small: '1M', balanced: '3M', high: '8M' };
const MPEG4_Q: Record<Quality, string> = { small: '8', balanced: '5', high: '2' };

type ResolvedCodec = 'h264' | 'vp8' | 'mpeg4' | 'copy';

/** The video codec a container gets: the visitor's choice when the container holds it, else the container's usual. */
export function resolveVideoCodec(target: TargetId, codec: VideoCodec): ResolvedCodec {
  if (codec === 'copy') return 'copy';
  switch (target) {
    case 'webm':
      return 'vp8';
    case 'avi':
      return 'mpeg4';
    case 'mkv':
      return codec === 'vp8' ? 'vp8' : 'h264';
    default:
      return 'h264';
  }
}

/** Whether a job draws new frames from the file's picture, and so can change its colours; copied streams cannot. */
export function redrawsPicture(target: TargetId, settings: ConvertSettings, fastCut: boolean): boolean {
  const { output } = TARGETS[target];
  if (output === 'audio' || output === 'data') return false;
  return output !== 'video' || !(fastCut || resolveVideoCodec(target, settings.video.codec) === 'copy');
}

/** Limit the short side to `resolution` pixels without upscaling, keeping the aspect ratio. */
function scaleShortSide(resolution: number): string {
  const n = resolution;
  return `scale='if(gt(iw,ih),-2,min(${n},iw))':'if(gt(iw,ih),min(${n},ih),-2)'`;
}

/** The common 4:2:0 encoders need even dimensions; a GIF or a phone crop often has odd ones. */
const EVEN = 'scale=trunc(iw/2)*2:trunc(ih/2)*2';

function videoArgs(target: TargetId, settings: ConvertSettings, keepAudio: boolean, job: JobOptions = {}): string[] {
  const v = settings.video;
  const codec = job.fastCut ? 'copy' : resolveVideoCodec(target, v.codec);
  const kbps = job.videoKbps ? Math.max(1, Math.round(job.videoKbps)) : 0;
  // A size to fit sets an average bitrate with a ceiling, in place of constant quality.
  const rate = kbps ? ['-b:v', `${kbps}k`, '-maxrate', `${kbps}k`, '-bufsize', `${kbps * 2}k`] : null;
  const audioKbps = job.audioKbps ? Math.round(job.audioKbps) : v.audioBitrate;
  const out: string[] = ['-map', '0:v:0'];
  if (job.soundtrack) out.push('-map', '1:a:0');
  else if (keepAudio && !v.removeAudio) out.push('-map', '0:a:0?');
  if (codec === 'copy') {
    out.push('-c', 'copy', '-avoid_negative_ts', 'make_zero');
  } else {
    const filters: string[] = [];
    const crop = cropFilter(job.crop);
    if (crop) filters.push(crop);
    if (v.fps > 0) filters.push(`fps=${v.fps}`);
    if (v.resolution > 0) filters.push(scaleShortSide(v.resolution));
    filters.push(EVEN);
    if (job.removeHdr) filters.push(...hdrFilters(true));
    out.push('-vf', filters.join(','));
    const crf = (fallback: number) => String(v.crf ?? fallback);
    switch (codec) {
      case 'h264':
        out.push('-c:v', 'libx264', '-preset', X264_PRESET[v.speed], ...(rate ?? ['-crf', crf(CRF.h264[v.quality])]));
        break;
      case 'vp8':
        out.push('-c:v', 'libvpx', ...(rate ?? ['-b:v', VP8_BITRATE[v.quality], '-crf', crf(CRF.vp8[v.quality])]), ...VPX_SPEED[v.speed]);
        break;
      case 'mpeg4':
        out.push('-c:v', 'mpeg4', ...(rate ? rate.slice(0, 2) : ['-q:v', MPEG4_Q[v.quality]]));
        break;
    }
    out.push('-pix_fmt', 'yuv420p');
    const sound = job.soundtrack?.filter ? [job.soundtrack.filter] : [];
    if (!keepAudio || v.removeAudio) out.push('-an');
    else if (target === 'webm') out.push(...OPUS, '-b:a', `${audioKbps}k`, '-ar', '48000', '-af', [...sound, OPUS_LAYOUTS].join(','));
    else {
      out.push(...(target === 'avi' ? ['-c:a', 'libmp3lame'] : ['-c:a', 'aac']), '-b:a', `${audioKbps}k`);
      if (sound.length) out.push('-af', sound[0]!);
    }
  }
  if (codec === 'copy' && v.removeAudio) out.push('-an');
  if (target === 'mp4' || target === 'mov') out.push('-movflags', '+faststart');
  if (v.stripMetadata) out.push('-map_metadata', '-1');
  return out;
}

const LOSSY_BITRATE: Record<'mp3' | 'm4a' | 'opus', Record<Quality, number>> = {
  mp3: { small: 96, balanced: 192, high: 320 },
  m4a: { small: 96, balanced: 160, high: 256 },
  opus: { small: 48, balanced: 96, high: 160 },
};
const VORBIS_Q: Record<Quality, string> = { small: '3', balanced: '5', high: '8' };
/** Opus is 48 kHz only. Its bitrate is held close to the one asked for, so a file made to fit a size does. */
const OPUS = ['-c:a', 'libopus', '-vbr', 'constrained'];
/** libopus refuses the other speaker layouts, 5.1(side) among them (most films), so those become the nearest of these. */
const OPUS_LAYOUTS = 'aformat=channel_layouts=mono|stereo|3.0|quad|5.0|5.1|6.1|7.1';
/** Without it this build's FLAC encoder uses the source's short frames: a file from an MP3 came out up to six times larger. */
const FLAC_FRAME = ['-frame_size', '4096'];

function audioArgs(target: TargetId, settings: ConvertSettings, job: JobOptions = {}): string[] {
  const a = settings.audio;
  const out: string[] = ['-vn', '-map', '0:a:0'];
  if (job.fastCut) {
    out.push('-c:a', 'copy', '-avoid_negative_ts', 'make_zero');
    if (a.stripMetadata) out.push('-map_metadata', '-1');
    return out;
  }
  const fit = job.audioKbps ? Math.max(8, Math.round(job.audioKbps)) : null;
  const bitrate = (fallback: number) => `${fit ?? a.bitrate ?? fallback}k`;
  switch (target) {
    case 'mp3':
      out.push('-c:a', 'libmp3lame', '-b:a', bitrate(LOSSY_BITRATE.mp3[a.quality]), '-id3v2_version', '3');
      break;
    case 'm4a':
      out.push('-c:a', 'aac', '-b:a', bitrate(LOSSY_BITRATE.m4a[a.quality]), '-movflags', '+faststart');
      break;
    case 'opus':
      out.push(...OPUS, '-b:a', bitrate(LOSSY_BITRATE.opus[a.quality]));
      break;
    case 'ogg':
      out.push('-c:a', 'libvorbis', ...(fit || a.bitrate ? ['-b:a', bitrate(0)] : ['-q:a', VORBIS_Q[a.quality]]));
      break;
    case 'wav':
      out.push('-c:a', a.bitDepth === 24 ? 'pcm_s24le' : 'pcm_s16le');
      break;
    case 'flac':
      out.push('-c:a', 'flac', '-sample_fmt', a.bitDepth === 24 ? 's32' : 's16', ...FLAC_FRAME);
      break;
  }
  const filters: string[] = [];
  if (a.normalize) filters.push('loudnorm=I=-16:TP=-1.5:LRA=11');
  if (target === 'opus') filters.push(OPUS_LAYOUTS);
  if (filters.length) out.push('-af', filters.join(','));
  // loudnorm works at 192 kHz, so it needs an explicit rate after it. Opus takes 48 kHz only.
  const rate = target === 'opus' ? 48000 : a.sampleRate || (a.normalize ? 48000 : 0);
  if (rate > 0) out.push('-ar', String(rate));
  if (a.channels !== 'original') out.push('-ac', a.channels === 'mono' ? '1' : '2');
  if (a.stripMetadata) out.push('-map_metadata', '-1');
  return out;
}

/** The frame-rate and size part of an animation's filter chain. */
function animationChain(settings: ConvertSettings, withFps: boolean, job: JobOptions): string {
  const n = settings.animation;
  const parts: string[] = [];
  const cut = cropFilter(job.crop);
  if (cut) parts.push(cut);
  if (withFps) parts.push(`fps=${n.fps}`);
  if (n.width > 0) parts.push(`scale='min(${n.width},iw)':-1:flags=lanczos`);
  if (job.removeHdr) parts.push(...hdrFilters(false));
  return parts.join(',') || 'null';
}

function gifFilter(chain: string, settings: ConvertSettings): string {
  const n = settings.animation;
  const dither = n.dither === 'bayer' ? 'bayer:bayer_scale=3' : n.dither;
  return (
    `[0:v]${chain},split[a][b];[a]palettegen=max_colors=${n.colors}:stats_mode=diff[p];` +
    `[b][p]paletteuse=dither=${dither}:diff_mode=rectangle`
  );
}

function animationArgs(target: TargetId, settings: ConvertSettings, withFps: boolean, job: JobOptions = {}): string[] {
  const n = settings.animation;
  const chain = animationChain(settings, withFps, job);
  switch (target) {
    case 'gif':
      return ['-filter_complex', gifFilter(chain, settings), '-loop', n.loop ? '0' : '-1'];
    case 'webp-anim':
      return ['-vf', chain, '-c:v', 'libwebp_anim', '-lossless', '0', '-q:v', String(n.quality), '-loop', n.loop ? '0' : '1', '-an'];
    default:
      return ['-vf', chain, '-c:v', 'apng', '-plays', n.loop ? '0' : '1', '-f', 'apng', '-an'];
  }
}

function framesArgs(target: TargetId, settings: ConvertSettings, job: JobOptions): string[] {
  const f = settings.frames;
  const filters: string[] = [];
  const cut = cropFilter(job.crop);
  if (cut) filters.push(cut);
  if (f.fps > 0) filters.push(`fps=${f.fps}`);
  if (f.width > 0) filters.push(`scale='min(${f.width},iw)':-1:flags=lanczos`);
  const out: string[] = [];
  if (!filters.length) out.push('-fps_mode', 'passthrough');
  if (job.removeHdr) filters.push(...hdrFilters(false));
  if (filters.length) out.push('-vf', filters.join(','));
  out.push('-frames:v', String(f.maxFrames));
  if (target === 'frames-jpg') out.push('-q:v', '2');
  return out;
}

/** The plan for one file of `kind` (with extension `ext`) converted to `target`. */
export function buildFfmpegPlan(
  kind: InputKind,
  ext: string,
  target: TargetId,
  base: ConvertSettings,
  job: JobOptions = {},
): FfmpegPlan {
  const hdr = job.removeHdr && redrawsPicture(target, base, Boolean(job.fastCut)) ? job.removeHdr : null;
  const plan = planFor(kind, ext, target, base, { ...job, removeHdr: hdr });
  return hdr ? { ...plan, extra: { name: HDR_LUT_NAME, text: hdrCube(hdr) } } : plan;
}

function planFor(
  kind: InputKind,
  ext: string,
  target: TargetId,
  base: ConvertSettings,
  job: JobOptions,
): FfmpegPlan {
  const input = inputName(ext);
  const t = TARGETS[target];
  const trim = trimArgs(job);
  const settings: ConvertSettings = job.animation ? { ...base, animation: { ...base.animation, ...job.animation } } : base;
  const file = (name: string) => ({ kind: 'file' as const, name });

  if (target === 'frame') {
    const at = settings.frames.at > 0 ? ['-ss', secs(settings.frames.at)] : [];
    const cut = cropFilter(job.crop);
    const filters = [...(cut ? [cut] : []), ...(job.removeHdr ? hdrFilters(false) : [])];
    return { inputs: [input], args: [...at, '-i', input, ...(filters.length ? ['-vf', filters.join(',')] : []), '-frames:v', '1', 'output.png'], output: file('output.png'), span: null };
  }
  if (target === 'gif-still') {
    const filter = '[0:v]split[a][b];[a]palettegen[p];[b][p]paletteuse';
    return { inputs: [input], args: ['-i', input, '-filter_complex', filter, '-frames:v', '1', 'output.gif'], output: file('output.gif'), span: null };
  }

  const head = [...trim.before, '-i', input, ...trim.after];
  const name = `output.${t.ext}`;
  switch (t.output) {
    case 'video':
      return { inputs: [input], args: [...head, ...videoArgs(target, settings, kind !== 'animation', job), name], output: file(name), span: trim.span };
    case 'audio':
      return { inputs: [input], args: [...head, ...audioArgs(target, settings, job), name], output: file(name), span: trim.span };
    case 'animation':
      return { inputs: [input], args: [...head, ...animationArgs(target, settings, true, job), name], output: file(name), span: trim.span };
    case 'frames': {
      const ext2 = target === 'frames-jpg' ? 'jpg' : 'png';
      return {
        inputs: [input],
        args: [...head, ...framesArgs(target, settings, job), `frame_%05d.${ext2}`],
        output: { kind: 'sequence', prefix: 'frame_', ext: ext2 },
        span: trim.span,
      };
    }
    default:
      throw new Error(`No ffmpeg plan for ${target}`);
  }
}

/** Targets a set of pictures can be combined into. */
export const COMBINE_TARGETS: readonly TargetId[] = ['gif', 'webp-anim', 'apng', 'mp4', 'webm'];

/**
 * The plan for `count` pictures, already drawn to one size as `frame_00001.png` onward, played in order as an
 * animation or a video.
 */
export function buildCombinePlan(count: number, target: TargetId, settings: ConvertSettings): FfmpegPlan {
  const inputs = Array.from({ length: count }, (_, i) => `frame_${String(i + 1).padStart(5, '0')}.png`);
  const rate = secs(1 / settings.animation.secondsPerImage);
  const head = ['-framerate', rate, '-i', 'frame_%05d.png'];
  const name = `output.${TARGETS[target].ext}`;
  // The frames are already at their final size, so the animation chain only needs no fps change and no scale.
  const sized: ConvertSettings = { ...settings, animation: { ...settings.animation, width: 0 } };
  const body =
    TARGETS[target].output === 'animation'
      ? animationArgs(target, sized, false)
      : // A slideshow video: hold the frame rate up so every player seeks it well, and drop the absent audio.
        [...videoArgs(target, { ...settings, video: { ...settings.video, fps: 0, resolution: 0, codec: 'auto' } }, false), '-r', '30'];
  return { inputs, args: [...head, ...body, name], output: { kind: 'file', name }, span: null };
}

/** Formats pictures with a sound can be saved in. */
export const SOUNDTRACK_TARGETS: readonly TargetId[] = ['mp4', 'mov', 'webm', 'mkv'];

/** The part of a sound that plays over pictures, and how it ends. */
export interface SoundCut {
  start: number;
  /** The length of the video too: the pictures share it equally. */
  seconds: number;
  fadeOut: boolean;
}

/** The fade is a second and a half, or half of a clip too short for that. */
const FADE_SECONDS = 1.5;

/**
 * The plan for `count` pictures, already drawn to one size as `frame_00001.png` onward, shown in order over part of a
 * sound. The sound is `sound.<ext>`, the last input; a video's sound does as well as a song.
 */
export function buildSoundtrackPlan(count: number, soundExt: string, cut: SoundCut, target: TargetId, settings: ConvertSettings, job: JobOptions = {}): FfmpegPlan {
  const pictures = Array.from({ length: count }, (_, i) => `frame_${String(i + 1).padStart(5, '0')}.png`);
  const sound = inputName(soundExt).replace('input', 'sound');
  const length = secs(cut.seconds);
  const fade = Math.min(FADE_SECONDS, cut.seconds / 2);
  const name = `output.${TARGETS[target].ext}`;
  const video = { ...settings.video, codec: 'auto' as const, removeAudio: false, fps: SOUNDTRACK_FPS };
  return {
    inputs: [...pictures, sound],
    args: [
      // A rate written as a fraction, so three pictures over ten seconds do not drift from the sound.
      '-framerate', `${count * 1000}/${Math.round(cut.seconds * 1000)}`, '-i', 'frame_%05d.png',
      ...(cut.start > 0 ? ['-ss', secs(cut.start)] : []), '-t', length, '-i', sound,
      ...videoArgs(target, { ...settings, video }, true, {
        ...job,
        soundtrack: { filter: cut.fadeOut ? `afade=t=out:st=${secs(cut.seconds - fade)}:d=${secs(fade)}` : null },
      }),
      '-t', length, name,
    ],
    output: { kind: 'file', name },
    span: cut.seconds,
  };
}
/** Enough for every player to seek a still well; the repeated frames cost next to nothing in the file. */
const SOUNDTRACK_FPS = 30;

/**
 * The plan that puts a picture and a sound kept as separate files into one, or tidies a single one, copying both as they
 * are. The files are pieces for streaming, whose length and index some players do not find; the copy has both in place.
 */
export function buildJoinPlan(videoExt: string | null, audioExt: string | null, container: TargetId): FfmpegPlan {
  const inputs = [...(videoExt ? [`picture.${videoExt}`] : []), ...(audioExt ? [`sound.${audioExt}`] : [])];
  const name = `output.${TARGETS[container].ext}`;
  return {
    inputs,
    args: [
      ...inputs.flatMap((input) => ['-i', input]),
      ...(videoExt ? ['-map', '0:v:0'] : []),
      ...(audioExt ? ['-map', `${inputs.length - 1}:a:0`] : []),
      '-c', 'copy',
      ...(container === 'mp4' || container === 'm4a' ? ['-movflags', '+faststart'] : []),
      name,
    ],
    output: { kind: 'file', name },
    span: null,
  };
}

/** The decode-only plan for a picture the browser cannot open itself (TIFF outside Safari, for one): to PNG. */
export function buildDecodePlan(ext: string): FfmpegPlan {
  const input = inputName(ext);
  return { inputs: [input], args: ['-i', input, '-frames:v', '1', 'decoded.png'], output: { kind: 'file', name: 'decoded.png' }, span: null };
}
