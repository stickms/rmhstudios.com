/**
 * Fitting a file under a size (the compressor, and the converter's "Fit under"). Pure: the bitrates a length of video
 * or sound can afford, how far to step down after an attempt came out too big, and the ladder a GIF walks down. The
 * engine (`components/toolbox/convert/run-job.ts`) encodes, measures and retries with these.
 */
import { extensionOf, type InputKind, type TargetId } from './formats';
import type { AnimationSettings } from './settings';

/** The share of a file the container and its index take, held back from the bitrate budget. */
const OVERHEAD = 0.04;

/** Kilobits per second that `bytes` allows over `seconds`, less the container's share. */
export function budgetKbps(bytes: number, seconds: number): number {
  if (!(seconds > 0) || !(bytes > 0)) return 0;
  return ((bytes * 8) / 1000 / seconds) * (1 - OVERHEAD);
}

/** The lowest video bitrate worth encoding: below it a picture is mush, and the visitor is told the size is too small. */
export const MIN_VIDEO_KBPS = 40;
/** The lowest sound bitrate worth encoding. */
export const MIN_AUDIO_KBPS = 16;

/**
 * Video and sound bitrates that fit `bytes` over `seconds`. Sound gets at most `audioKbps` and at most a sixth of the
 * budget, and never less than 24 kbps while there is sound to keep. `null` when the video would fall below
 * {@link MIN_VIDEO_KBPS}.
 */
export function fitVideoBitrates(
  bytes: number,
  seconds: number,
  audioKbps: number,
  hasAudio: boolean,
): { videoKbps: number; audioKbps: number } | null {
  const total = budgetKbps(bytes, seconds);
  const audio = hasAudio ? Math.max(24, Math.min(audioKbps, total / 6)) : 0;
  const video = total - audio;
  if (video < MIN_VIDEO_KBPS) return null;
  return { videoKbps: Math.floor(video), audioKbps: Math.floor(audio) };
}

/** A sound bitrate that fits `bytes` over `seconds`, at most `max`; `null` below {@link MIN_AUDIO_KBPS}. */
export function fitAudioBitrate(bytes: number, seconds: number, max = 320): number | null {
  const kbps = budgetKbps(bytes, seconds);
  if (kbps < MIN_AUDIO_KBPS) return null;
  return Math.floor(Math.min(kbps, max));
}

/** How much to scale the bitrates after an attempt came out at `actual` bytes against a `target`, with a margin. */
export function retryFactor(actual: number, target: number): number {
  return Math.min(0.95, (target / actual) * 0.92);
}

/** How many times the engine re-encodes before it gives up and reports the smallest result it made. */
export const MAX_FIT_ATTEMPTS = 4;

/**
 * The GIF and animated WebP ladder: each step after the first narrows the picture, slows the frame rate and, for a
 * GIF, uses fewer colours. Bitrate does not apply to them, so this is how they shrink.
 */
export function animationStep(base: AnimationSettings, sourceWidth: number, attempt: number): Partial<AnimationSettings> {
  if (attempt <= 0) return {};
  const startWidth = base.width > 0 ? Math.min(base.width, sourceWidth || base.width) : sourceWidth || 480;
  const width = Math.max(96, Math.round((startWidth * 0.75 ** attempt) / 2) * 2);
  const fps = Math.max(5, Math.round(base.fps * 0.85 ** attempt));
  const colors = Math.max(32, Math.round(base.colors / 2 ** Math.max(0, attempt - 1)));
  const quality = Math.max(20, base.quality - 15 * attempt);
  return { width, fps, colors, quality };
}

/** The format a file stays in when only its size or length changes; `null` when it has no target of its own. */
export function sameFormatTarget(kind: InputKind, name: string): TargetId | null {
  const ext = extensionOf(name);
  const map: Record<string, TargetId> = {
    mp4: 'mp4', m4v: 'mp4', mov: 'mov', qt: 'mov', webm: 'webm', mkv: 'mkv', avi: 'avi', gif: 'gif',
    mp3: 'mp3', m4a: 'm4a', aac: 'm4a', wav: 'wav', ogg: 'ogg', oga: 'ogg', opus: 'opus', flac: 'flac',
    png: 'png', jpg: 'jpg', jpeg: 'jpg', jfif: 'jpg', webp: 'webp', avif: 'avif', bmp: 'bmp',
  };
  const id = map[ext] ?? null;
  if (!id) return null;
  if (kind === 'animation' && id !== 'gif') return null;
  return id;
}

/**
 * The format the compressor writes a file in: its own when that format can be made smaller, else the nearest that
 * can. Lossless sound becomes MP3, a BMP becomes JPEG, an AVI or other old container becomes MP4.
 */
export function compressTarget(kind: InputKind, name: string): TargetId {
  const same = sameFormatTarget(kind, name);
  switch (kind) {
    case 'video':
      return same === 'webm' || same === 'mov' || same === 'mkv' || same === 'mp4' ? same : 'mp4';
    case 'animation':
      return 'gif';
    case 'audio':
      return same === 'mp3' || same === 'm4a' || same === 'ogg' || same === 'opus' ? same : 'mp3';
    case 'image':
      return same === 'jpg' || same === 'webp' || same === 'avif' || same === 'png' ? same : 'jpg';
    case 'data':
      return 'json';
  }
}

/** Sizes offered as presets, in bytes (MB here is 1,000,000 bytes, as upload limits count it). */
export const SIZE_PRESETS_MB: readonly number[] = [1, 5, 8, 10, 25, 50, 100];

/** "8", "8 MB", "750kb", "1.5 GB" as bytes; `null` when it is not a size. Bare numbers are megabytes. */
export function parseSize(text: string): number | null {
  const m = /^\s*(\d+(?:\.\d+)?)\s*(b|kb|k|mb|m|gb|g)?\s*$/i.exec(text);
  if (!m) return null;
  const value = Number(m[1]);
  const unit = (m[2] ?? 'mb').toLowerCase();
  const mult = unit.startsWith('g') ? 1e9 : unit.startsWith('m') ? 1e6 : unit.startsWith('k') ? 1e3 : 1;
  const bytes = Math.round(value * mult);
  return bytes > 0 ? bytes : null;
}
