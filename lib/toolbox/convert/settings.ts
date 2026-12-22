/**
 * The file converter's settings, one group per kind of output. Each group has a few simple choices on show and more
 * behind "Advanced"; every default is chosen to give a small, widely playable file without the visitor touching
 * anything. Remembered on the device (`parseConvertSettings` reads a stored copy back, field by field).
 */

export type Quality = 'small' | 'balanced' | 'high';
/**
 * VP9 and H.265 are not offered. Measured on 2026-12-18 in ffmpeg.wasm 0.12's single-threaded core: libvpx-vp9 crashed
 * the browser tab in about half of the runs (with and without sound, realtime and good deadlines), which loses every
 * file in the queue, and libx265 never finished a two-second 320×240 clip. WebM is written with VP8, which did not fail
 * once, and MP4, MOV and MKV with H.264.
 */
export type VideoCodec = 'auto' | 'h264' | 'vp8' | 'copy';
export type EncoderSpeed = 'fastest' | 'fast' | 'medium' | 'slow';

export interface VideoSettings {
  quality: Quality;
  /** The short side's most pixels (720 is "720p"); 0 keeps the original size. */
  resolution: number;
  codec: VideoCodec;
  /** Overrides the quality's constant-rate factor when set. */
  crf: number | null;
  speed: EncoderSpeed;
  /** 0 keeps the source frame rate. */
  fps: number;
  removeAudio: boolean;
  /** Turn HDR video into standard colours (`hdr.ts`), in every picture made from it: a video, a GIF or its frames. */
  removeHdr: boolean;
  audioBitrate: number;
  stripMetadata: boolean;
}

export interface AudioSettings {
  quality: Quality;
  /** Overrides the quality's bitrate for lossy formats (kbps), when set. */
  bitrate: number | null;
  /** 0 keeps the source rate. */
  sampleRate: number;
  channels: 'original' | 'mono' | 'stereo';
  bitDepth: 16 | 24;
  normalize: boolean;
  stripMetadata: boolean;
}

export interface AnimationSettings {
  fps: number;
  /** Widest in pixels; 0 keeps the source width. */
  width: number;
  loop: boolean;
  colors: number;
  dither: 'sierra2_4a' | 'floyd_steinberg' | 'bayer' | 'none';
  /** WebP quality, 1 to 100. */
  quality: number;
  /** When pictures are combined into an animation: how long each one shows, in seconds. */
  secondsPerImage: number;
}

export interface FramesSettings {
  /** Frames taken per second of video; 0 takes every frame. */
  fps: number;
  /** Widest in pixels; 0 keeps the source width. */
  width: number;
  /** The most frames written, so a long video cannot fill the browser's memory. */
  maxFrames: number;
  /** For a single frame: seconds from the start. */
  at: number;
}

export interface ImageSettings {
  quality: number;
  /** The longest side's most pixels; 0 keeps the original size. */
  maxSide: number;
  /** Exact size, when set (0 means "follow the other side"). Overrides `maxSide`. */
  width: number;
  height: number;
  /** What transparent pixels become in formats without transparency (JPEG, BMP). */
  background: string;
  icoSizes: number[];
}

export interface DataSettings {
  indent: 2 | 4 | 0;
  csvDelimiter: ',' | ';' | '\t' | '|';
  csvHeader: boolean;
  /** Turn CSV cells that look like numbers and booleans into them. */
  csvInfer: boolean;
  /**
   * Write a cell that a spreadsheet would run as a formula (`=`, `+`, `-`, `@`, a tab or a return first) with a `'`
   * before it, so a CSV made from someone else's data cannot run anything when opened. Numbers are left alone.
   */
  csvGuard: boolean;
}

export interface ConvertSettings {
  video: VideoSettings;
  audio: AudioSettings;
  animation: AnimationSettings;
  frames: FramesSettings;
  image: ImageSettings;
  data: DataSettings;
}

export const DEFAULT_SETTINGS: ConvertSettings = {
  video: {
    quality: 'balanced',
    resolution: 0,
    codec: 'auto',
    crf: null,
    speed: 'fast',
    fps: 0,
    removeAudio: false,
    // The encoders here write 8-bit video, which holds HDR badly, so standard colours are the better file.
    removeHdr: true,
    audioBitrate: 128,
    stripMetadata: true,
  },
  audio: {
    quality: 'balanced',
    bitrate: null,
    sampleRate: 0,
    channels: 'original',
    bitDepth: 16,
    normalize: false,
    stripMetadata: false,
  },
  animation: {
    fps: 12,
    width: 480,
    loop: true,
    colors: 256,
    dither: 'sierra2_4a',
    quality: 75,
    secondsPerImage: 0.5,
  },
  frames: { fps: 1, width: 0, maxFrames: 500, at: 0 },
  image: { quality: 85, maxSide: 0, width: 0, height: 0, background: '#ffffff', icoSizes: [16, 32, 48, 256] },
  data: { indent: 2, csvDelimiter: ',', csvHeader: true, csvInfer: true, csvGuard: true },
};

export const QUALITIES: readonly Quality[] = ['small', 'balanced', 'high'];
export const VIDEO_CODECS: readonly VideoCodec[] = ['auto', 'h264', 'vp8', 'copy'];
export const ENCODER_SPEEDS: readonly EncoderSpeed[] = ['fastest', 'fast', 'medium', 'slow'];
export const RESOLUTIONS: readonly number[] = [0, 2160, 1440, 1080, 720, 480, 360];
export const SAMPLE_RATES: readonly number[] = [0, 22050, 44100, 48000];
export const AUDIO_BITRATES: readonly number[] = [64, 96, 128, 160, 192, 256, 320];
export const GIF_FPS: readonly number[] = [8, 10, 12, 15, 20, 24, 30];
export const GIF_WIDTHS: readonly number[] = [240, 320, 480, 640, 800, 0];
export const FRAME_RATES: readonly number[] = [0, 0.2, 0.5, 1, 2, 5, 10, 24];
export const IMAGE_SIDES: readonly number[] = [0, 4096, 2560, 1920, 1280, 1024, 512];
export const ICO_SIZES: readonly number[] = [16, 24, 32, 48, 64, 128, 256];

const pick = <T>(value: unknown, allowed: readonly T[], fallback: T): T =>
  allowed.includes(value as T) ? (value as T) : fallback;
const num = (value: unknown, min: number, max: number, fallback: number): number =>
  typeof value === 'number' && Number.isFinite(value) && value >= min && value <= max ? value : fallback;
const numOrNull = (value: unknown, min: number, max: number): number | null =>
  typeof value === 'number' && Number.isFinite(value) && value >= min && value <= max ? value : null;
const bool = (value: unknown, fallback: boolean): boolean => (typeof value === 'boolean' ? value : fallback);
const obj = (value: unknown): Record<string, unknown> =>
  value && typeof value === 'object' && !Array.isArray(value) ? (value as Record<string, unknown>) : {};

/** A stored copy of the settings, each field kept only when it is valid; anything else is its default. */
export function parseConvertSettings(raw: unknown): ConvertSettings {
  const root = obj(raw);
  const d = DEFAULT_SETTINGS;
  const v = obj(root.video);
  const a = obj(root.audio);
  const n = obj(root.animation);
  const f = obj(root.frames);
  const i = obj(root.image);
  const da = obj(root.data);
  const icoSizes = Array.isArray(i.icoSizes) ? i.icoSizes.filter((s): s is number => ICO_SIZES.includes(s as number)) : [];
  return {
    video: {
      quality: pick(v.quality, QUALITIES, d.video.quality),
      resolution: pick(v.resolution, RESOLUTIONS, d.video.resolution),
      codec: pick(v.codec, VIDEO_CODECS, d.video.codec),
      crf: numOrNull(v.crf, 0, 63),
      speed: pick(v.speed, ENCODER_SPEEDS, d.video.speed),
      fps: num(v.fps, 0, 120, d.video.fps),
      removeAudio: bool(v.removeAudio, d.video.removeAudio),
      removeHdr: bool(v.removeHdr, d.video.removeHdr),
      audioBitrate: pick(v.audioBitrate, AUDIO_BITRATES, d.video.audioBitrate),
      stripMetadata: bool(v.stripMetadata, d.video.stripMetadata),
    },
    audio: {
      quality: pick(a.quality, QUALITIES, d.audio.quality),
      bitrate: AUDIO_BITRATES.includes(a.bitrate as number) ? (a.bitrate as number) : null,
      sampleRate: pick(a.sampleRate, SAMPLE_RATES, d.audio.sampleRate),
      channels: pick(a.channels, ['original', 'mono', 'stereo'] as const, d.audio.channels),
      bitDepth: pick(a.bitDepth, [16, 24] as const, d.audio.bitDepth),
      normalize: bool(a.normalize, d.audio.normalize),
      stripMetadata: bool(a.stripMetadata, d.audio.stripMetadata),
    },
    animation: {
      fps: pick(n.fps, GIF_FPS, d.animation.fps),
      width: pick(n.width, GIF_WIDTHS, d.animation.width),
      loop: bool(n.loop, d.animation.loop),
      colors: num(n.colors, 2, 256, d.animation.colors),
      dither: pick(n.dither, ['sierra2_4a', 'floyd_steinberg', 'bayer', 'none'] as const, d.animation.dither),
      quality: num(n.quality, 1, 100, d.animation.quality),
      secondsPerImage: num(n.secondsPerImage, 0.05, 10, d.animation.secondsPerImage),
    },
    frames: {
      fps: pick(f.fps, FRAME_RATES, d.frames.fps),
      width: pick(f.width, GIF_WIDTHS, d.frames.width),
      maxFrames: num(f.maxFrames, 1, 5000, d.frames.maxFrames),
      at: num(f.at, 0, 86400, d.frames.at),
    },
    image: {
      quality: num(i.quality, 1, 100, d.image.quality),
      maxSide: pick(i.maxSide, IMAGE_SIDES, d.image.maxSide),
      width: num(i.width, 0, 16384, d.image.width),
      height: num(i.height, 0, 16384, d.image.height),
      background: typeof i.background === 'string' && /^#[0-9a-f]{6}$/i.test(i.background) ? i.background : d.image.background,
      icoSizes: icoSizes.length > 0 ? [...new Set(icoSizes)].sort((x, y) => x - y) : d.image.icoSizes,
    },
    data: {
      indent: pick(da.indent, [2, 4, 0] as const, d.data.indent),
      csvDelimiter: pick(da.csvDelimiter, [',', ';', '\t', '|'] as const, d.data.csvDelimiter),
      csvHeader: bool(da.csvHeader, d.data.csvHeader),
      csvInfer: bool(da.csvInfer, d.data.csvInfer),
      csvGuard: bool(da.csvGuard, d.data.csvGuard),
    },
  };
}

/**
 * A time typed by a person as seconds: `90`, `1:30`, `01:02:03.5`. `null` for an empty field; `NaN` for one that is
 * not a time, so the field can say so.
 */
export function parseTime(text: string): number | null {
  const s = text.trim();
  if (s === '') return null;
  if (!/^\d+(?::\d{1,2}){0,2}(?:\.\d+)?$/.test(s)) return Number.NaN;
  const parts = s.split(':').map(Number);
  let total = 0;
  for (const part of parts) total = total * 60 + part;
  return total;
}

/** Seconds as `m:ss` or `h:mm:ss`, for a remaining time or a duration. */
export function formatClock(seconds: number): string {
  const s = Math.max(0, Math.round(seconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, '0');
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${sec}` : `${m}:${sec}`;
}
