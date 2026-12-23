/**
 * One file through the file tools: converted, clipped and fitted under a size, in one pass where it can be. The
 * converter, the compressor and the clipper all queue their files through here (`use-file-queue.ts`), so a file can be
 * clipped, converted and shrunk at once. The engines are ffmpeg.wasm (time-based media), the browser canvas (pictures)
 * and the data parsers (JSON, YAML, TOML, CSV); nothing leaves the device.
 */
import { zipSync } from 'fflate';
import { isFullCrop, type Crop } from '@/lib/toolbox/convert/crop';
import { convertDataText } from '@/lib/toolbox/convert/data';
import { buildCombinePlan, buildFfmpegPlan, buildSoundtrackPlan, redrawsPicture, type JobOptions, type SoundCut } from '@/lib/toolbox/convert/ffmpeg-args';
import { detectHdr } from '@/lib/toolbox/convert/hdr-detect';
import { TARGETS, engineFor, extensionOf, outputFileName, type InputKind, type TargetId } from '@/lib/toolbox/convert/formats';
import type { ProbeInfo } from '@/lib/toolbox/convert/ffmpeg-log';
import type { ConvertSettings } from '@/lib/toolbox/convert/settings';
import {
  MAX_FIT_ATTEMPTS,
  MIN_VIDEO_KBPS,
  animationStep,
  fitAudioBitrate,
  fitVideoBitrates,
  retryFactor,
  sameFormatTarget,
} from '@/lib/toolbox/convert/size-target';
import { CanvasError, cropPicture, decodePicture, encodePicture, fitPicture, framesFromPictures, pictureSize } from './canvas-engine';
import { FfmpegError, probe, runPlan, type LoadProgress } from './ffmpeg-engine';

export type JobFailure =
  | FfmpegError['reason']
  | CanvasError['reason']
  | 'data-parse'
  | 'data-too-large'
  | 'toml-root'
  | 'csv-shape'
  | 'size-lossless'
  | 'no-length';

export class JobError extends Error {
  constructor(
    readonly reason: JobFailure,
    readonly detail = '',
  ) {
    super(reason);
  }
}

export interface Job {
  file: File;
  kind: InputKind;
  target: TargetId;
  trim?: { start: number | null; end: number | null };
  fastCut?: boolean;
  /** The part of the frame to keep, as fractions (`crop.ts`); a fast cut keeps the whole frame. */
  crop?: Crop | null;
  /** Fit under this many bytes; null or absent for no limit. */
  maxBytes?: number | null;
  /**
   * The compressor's promise: a file that comes out no smaller, in its own format and uncut, is handed back as it was
   * rather than replaced by a bigger copy.
   */
  neverLarger?: boolean;
}

export interface JobResult {
  blob: Blob;
  name: string;
  /** The size could not be reached; this is the smallest result made. */
  overSize?: boolean;
  /** Re-encoding made it no smaller, so this is the original file (`Job.neverLarger`). */
  kept?: boolean;
  /** HDR was turned into standard colours, so the original is not the same picture. */
  hdrRemoved?: boolean;
}

export type JobStage = 'loading' | 'reading' | 'working' | 'fitting' | 'packing';

export interface JobHooks {
  onStage?: (stage: JobStage, attempt?: number) => void;
  onProgress?: (fraction: number) => void;
  onLoadProgress?: (p: LoadProgress) => void;
}

const blobOf = (data: Uint8Array, mime: string) => new Blob([data as BlobPart], { type: mime });

function rethrow(err: unknown): never {
  if (err instanceof JobError) throw err;
  if (err instanceof FfmpegError || err instanceof CanvasError) throw new JobError(err.reason, err instanceof FfmpegError ? err.log : '');
  throw new JobError('unknown', String(err));
}

/** The seconds a job covers: its trim, else the whole file. */
function coveredSeconds(info: ProbeInfo, trim: Job['trim']): number | null {
  if (info.duration == null) return null;
  const start = trim?.start ?? 0;
  const end = trim?.end != null ? Math.min(trim.end, info.duration) : info.duration;
  return end > start ? end - start : null;
}

async function runTimed(job: Job, settings: ConvertSettings, hooks: JobHooks): Promise<JobResult> {
  let removeHdr: JobOptions['removeHdr'] = null;
  let info: ProbeInfo | null = null;
  if (settings.video.removeHdr && job.kind === 'video' && redrawsPicture(job.target, settings, Boolean(job.fastCut))) {
    const check = await detectHdr(job.file);
    if (check === 'unknown') {
      hooks.onStage?.('reading');
      info = await probe(job.file, extensionOf(job.file.name), hooks.onLoadProgress);
      if (info.hdr) removeHdr = { transfer: info.hdr, peak: null };
    } else if (check !== 'sdr') removeHdr = check;
  }
  const result = await encodeTimed(job, settings, hooks, removeHdr, info);
  return removeHdr ? { ...result, hdrRemoved: true } : result;
}

async function encodeTimed(
  job: Job,
  settings: ConvertSettings,
  hooks: JobHooks,
  removeHdr: JobOptions['removeHdr'],
  probed: ProbeInfo | null,
): Promise<JobResult> {
  const ext = extensionOf(job.file.name);
  const target = TARGETS[job.target];
  const name = outputFileName(job.file.name, job.target);
  const options: JobOptions = { trim: job.trim, fastCut: job.fastCut, crop: job.fastCut ? null : job.crop, removeHdr };
  const encode = async (opts: JobOptions, duration?: number | null) => {
    const { files } = await runPlan(buildFfmpegPlan(job.kind, ext, job.target, settings, opts), [job.file], {
      onProgress: hooks.onProgress,
      onLoadProgress: hooks.onLoadProgress,
      duration,
    });
    if (target.output === 'frames') {
      hooks.onStage?.('packing');
      // Pictures are compressed already; store them as they are.
      const zip = zipSync(Object.fromEntries(files.map((f) => [f.name, [f.data, { level: 0 }]])));
      return blobOf(zip, target.mime);
    }
    return blobOf(files[0]!.data, target.mime);
  };

  const limit = job.maxBytes && !job.fastCut && target.output !== 'frames' && job.target !== 'frame' ? job.maxBytes : null;
  if (!limit) {
    hooks.onStage?.('working');
    return { blob: await encode(options), name };
  }

  if (job.target === 'wav' || job.target === 'flac') throw new JobError('size-lossless');
  hooks.onStage?.('reading');
  const info = probed ?? (await probe(job.file, ext, hooks.onLoadProgress));
  const seconds = coveredSeconds(info, job.trim);
  let smallest: Blob | null = null;
  // A file already under the limit is aimed at its own size (its share of it, when clipped), not at the limit, so
  // fitting it never spends more bits than the source had. Pulling the sound out of a video keeps the limit: the
  // picture's bytes are not the sound's.
  const sameMedia = (job.kind === 'video' && target.output === 'video') || (job.kind === 'audio' && target.output === 'audio');
  const share = seconds != null && info.duration ? Math.min(1, seconds / info.duration) : 1;
  const aim = sameMedia ? Math.min(limit, Math.max(1, Math.floor(job.file.size * share))) : limit;

  if (target.output === 'animation') {
    for (let attempt = 0; attempt < MAX_FIT_ATTEMPTS + 2; attempt++) {
      hooks.onStage?.(attempt === 0 ? 'working' : 'fitting', attempt);
      const blob = await encode({ ...options, animation: animationStep(settings.animation, info.width ?? 0, attempt) }, info.duration);
      if (blob.size <= limit) return { blob, name };
      if (!smallest || blob.size < smallest.size) smallest = blob;
    }
    return { blob: smallest!, name, overSize: true };
  }

  if (seconds == null) throw new JobError('no-length');
  if (target.output === 'video') {
    const keepAudio = info.hasAudio && !settings.video.removeAudio && job.kind !== 'animation';
    const fit = fitVideoBitrates(aim, seconds, settings.video.audioBitrate, keepAudio);
    if (!fit) throw new JobError('too-small');
    const { audioKbps } = fit;
    let { videoKbps } = fit;
    for (let attempt = 0; attempt < MAX_FIT_ATTEMPTS; attempt++) {
      hooks.onStage?.(attempt === 0 ? 'working' : 'fitting', attempt);
      const blob = await encode({ ...options, videoKbps, audioKbps: keepAudio ? audioKbps : undefined }, info.duration);
      if (blob.size <= limit) return { blob, name };
      if (!smallest || blob.size < smallest.size) smallest = blob;
      const k = retryFactor(blob.size, aim);
      videoKbps = Math.floor(videoKbps * k);
      if (videoKbps < MIN_VIDEO_KBPS) break;
    }
    return { blob: smallest!, name, overSize: true };
  }

  // Sound.
  let kbps = fitAudioBitrate(aim, seconds);
  if (kbps == null) throw new JobError('too-small');
  for (let attempt = 0; attempt < MAX_FIT_ATTEMPTS; attempt++) {
    hooks.onStage?.(attempt === 0 ? 'working' : 'fitting', attempt);
    const blob = await encode({ ...options, audioKbps: kbps }, info.duration);
    if (blob.size <= limit) return { blob, name };
    if (!smallest || blob.size < smallest.size) smallest = blob;
    kbps = Math.floor(kbps * retryFactor(blob.size, aim));
    if (kbps < 16) break;
  }
  return { blob: smallest!, name, overSize: true };
}

async function runPicture(job: Job, settings: ConvertSettings, hooks: JobHooks): Promise<JobResult> {
  const name = outputFileName(job.file.name, job.target);
  hooks.onStage?.('reading');
  const picture = await cropPicture(await decodePicture(job.file, hooks.onLoadProgress), job.crop);
  hooks.onStage?.('working');
  if (job.target === 'gif-still') {
    const png = await encodePicture(picture, 'png', settings.image, pictureSize(picture, settings.image));
    const { files } = await runPlan(buildFfmpegPlan('image', 'png', 'gif-still', settings), [png], { onLoadProgress: hooks.onLoadProgress });
    return { blob: blobOf(files[0]!.data, 'image/gif'), name };
  }
  if (job.maxBytes && job.target !== 'ico') {
    try {
      return { blob: await fitPicture(picture, job.target, settings.image, job.maxBytes), name };
    } catch (err) {
      if (err instanceof CanvasError && err.reason === 'too-small') throw new JobError('too-small');
      throw err;
    }
  }
  return { blob: await encodePicture(picture, job.target, settings.image, pictureSize(picture, settings.image)), name };
}

/** The largest data file converted: 20 MB. */
export const MAX_DATA_BYTES = 20 * 1024 * 1024;

async function runData(job: Job, settings: ConvertSettings, hooks: JobHooks): Promise<JobResult> {
  hooks.onStage?.('working');
  // Parsing builds the whole document in memory several times over; past this the tab could run out of memory.
  if (job.file.size > MAX_DATA_BYTES) throw new JobError('data-too-large');
  const result = convertDataText(await job.file.text(), job.file.name, job.target, settings.data);
  if (!result.ok) throw new JobError(result.reason === 'parse' ? 'data-parse' : result.reason === 'unsupported' ? 'unknown' : result.reason, result.reason === 'parse' ? result.message : '');
  return { blob: new Blob([result.text], { type: `${TARGETS[job.target].mime};charset=utf-8` }), name: outputFileName(job.file.name, job.target) };
}

/** Run one job to its result, or throw a {@link JobError}. */
export async function runJob(job: Job, settings: ConvertSettings, hooks: JobHooks = {}): Promise<JobResult> {
  let result: JobResult;
  try {
    switch (engineFor(job.kind, job.target)) {
      case 'data':
        result = await runData(job, settings, hooks);
        break;
      case 'canvas':
        result = await runPicture(job, settings, hooks);
        break;
      default:
        result = job.kind === 'image' ? await runPicture(job, settings, hooks) : await runTimed(job, settings, hooks);
    }
  } catch (err) {
    rethrow(err);
  }
  const uncut = job.trim?.start == null && job.trim?.end == null && isFullCrop(job.crop);
  if (job.neverLarger && uncut && !result.hdrRemoved && result.blob.size >= job.file.size && sameFormatTarget(job.kind, job.file.name) === job.target) {
    return { blob: job.file, name: job.file.name, kept: true, overSize: job.maxBytes != null && job.file.size > job.maxBytes };
  }
  return result;
}

/** Pictures played in order as an animation or a slideshow video. */
export async function runCombine(files: readonly File[], target: TargetId, settings: ConvertSettings, hooks: JobHooks = {}): Promise<JobResult> {
  try {
    hooks.onStage?.('reading');
    const animated = TARGETS[target].output === 'animation';
    const frames = await framesFromPictures(files, animated ? settings.animation.width : 1920);
    hooks.onStage?.('working');
    const plan = buildCombinePlan(frames.length, target, settings);
    const { files: out } = await runPlan(plan, frames, {
      onProgress: hooks.onProgress,
      onLoadProgress: hooks.onLoadProgress,
      duration: frames.length * settings.animation.secondsPerImage,
    });
    return { blob: blobOf(out[0]!.data, TARGETS[target].mime), name: `animation.${TARGETS[target].ext}` };
  } catch (err) {
    rethrow(err);
  }
}

/** A sound and the part of it to play over pictures. */
export interface Soundtrack extends SoundCut {
  file: File;
}

/** Pictures shown in order over part of a sound, as a video the length of that part. */
export async function runSoundtrack(
  files: readonly File[],
  sound: Soundtrack,
  target: TargetId,
  settings: ConvertSettings,
  maxBytes: number | null,
  hooks: JobHooks = {},
): Promise<JobResult> {
  try {
    hooks.onStage?.('reading');
    const inputs = [...(await framesFromPictures(files, 1920)), sound.file];
    const stem = (files[0]?.name ?? 'pictures').replace(/\.[^./\\]+$/, '');
    const name = `${stem}-music.${TARGETS[target].ext}`;
    const encode = async (rates: Pick<JobOptions, 'videoKbps' | 'audioKbps'>, attempt = 0) => {
      hooks.onStage?.(attempt === 0 ? 'working' : 'fitting', attempt);
      const plan = buildSoundtrackPlan(files.length, extensionOf(sound.file.name), sound, target, settings, rates);
      const { files: out } = await runPlan(plan, inputs, { onProgress: hooks.onProgress, onLoadProgress: hooks.onLoadProgress });
      return blobOf(out[0]!.data, TARGETS[target].mime);
    };
    if (!maxBytes) return { blob: await encode({}), name };
    const fit = fitVideoBitrates(maxBytes, sound.seconds, settings.video.audioBitrate, true);
    if (!fit) throw new JobError('too-small');
    let { videoKbps } = fit;
    let smallest: Blob | null = null;
    for (let attempt = 0; attempt < MAX_FIT_ATTEMPTS && videoKbps >= MIN_VIDEO_KBPS; attempt++) {
      const blob = await encode({ videoKbps, audioKbps: fit.audioKbps }, attempt);
      if (blob.size <= maxBytes) return { blob, name };
      if (!smallest || blob.size < smallest.size) smallest = blob;
      videoKbps = Math.floor(videoKbps * retryFactor(blob.size, maxBytes));
    }
    return { blob: smallest!, name, overSize: true };
  } catch (err) {
    rethrow(err);
  }
}
