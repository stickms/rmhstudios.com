/**
 * Reading ffmpeg's log: a file's length, size and streams from its banner, how far an encode has got, and what went
 * wrong when one fails, as a reason the UI can put in words. Pure.
 */

import type { HdrTransfer } from './hdr';

export interface ProbeInfo {
  /** Seconds, or null when the container does not say (a raw stream, some GIFs). */
  duration: number | null;
  width: number | null;
  height: number | null;
  hasVideo: boolean;
  hasAudio: boolean;
  /** How the video holds HDR brightness, or null for ordinary video. */
  hdr: HdrTransfer | null;
}

/** `HH:MM:SS.xx` as seconds; null for `N/A` or anything else. */
export function clockToSeconds(text: string): number | null {
  const m = /^(\d+):(\d{2}):(\d{2}(?:\.\d+)?)$/.exec(text.trim());
  return m ? Number(m[1]) * 3600 + Number(m[2]) * 60 + Number(m[3]) : null;
}

/** What an input is, from the lines ffmpeg prints about it (`-i file`). Only the first input is read. */
export function parseProbe(log: string): ProbeInfo {
  const info: ProbeInfo = { duration: null, width: null, height: null, hasVideo: false, hasAudio: false, hdr: null };
  const inputPart = log.split(/\n(?:Output #0|Stream mapping:)/)[0] ?? log;
  const duration = /Duration:\s*([\d:.]+|N\/A)/.exec(inputPart);
  if (duration) info.duration = clockToSeconds(duration[1]!);
  for (const line of inputPart.split('\n')) {
    if (!/^\s*Stream #0:\d+/.test(line)) continue;
    if (/: Video: /.test(line)) {
      // An MP3's cover art is a "video" stream too; it is marked attached_pic.
      if (/attached pic/.test(line)) continue;
      info.hasVideo = true;
      if (/\bsmpte2084\b/.test(line)) info.hdr = 'pq';
      else if (/\barib-std-b67\b/.test(line)) info.hdr = 'hlg';
      const size = /, (\d{2,5})x(\d{2,5})[, []/.exec(line);
      if (size && info.width == null) {
        info.width = Number(size[1]);
        info.height = Number(size[2]);
      }
    } else if (/: Audio: /.test(line)) {
      info.hasAudio = true;
    }
  }
  return info;
}

/** The output time an encode has reached, from its last `time=` progress line, in seconds. */
export function progressSeconds(line: string): number | null {
  const m = /time=\s*(-?[\d:.]+)/.exec(line);
  if (!m || m[1]!.startsWith('-')) return null;
  return clockToSeconds(m[1]!);
}

export type FfmpegFailure =
  | 'no-audio'
  | 'no-video'
  | 'unreadable'
  | 'memory'
  | 'copy-unsupported'
  | 'unknown';

/** Why a run failed, from the end of its log. */
export function classifyFailure(log: string): FfmpegFailure {
  if (/Stream map '0:a[^']*' matches no streams|does not contain any stream.*audio|Output file #0 does not contain any stream/i.test(log)) {
    return /0:v/.test(log) && !/0:a/.test(log) ? 'no-video' : 'no-audio';
  }
  if (/Stream map '0:v[^']*' matches no streams/i.test(log)) return 'no-video';
  if (/Cannot enlarge memory|Out of memory|OOM|Array buffer allocation failed|memory access out of bounds/i.test(log)) return 'memory';
  if (/Could not find tag for codec|codec not currently supported in container|Could not write header/i.test(log)) return 'copy-unsupported';
  if (/Invalid data found when processing input|could not find codec parameters|moov atom not found|Error opening input/i.test(log)) return 'unreadable';
  return 'unknown';
}

/**
 * The last `count` lines of a run's log worth showing someone: without the banner every run prints first (version,
 * compiler, build options, library versions), which says nothing about this file.
 */
export function logTail(lines: readonly string[], count = 30): string {
  const banner = /^\s*(ffmpeg version |built with |configuration: |lib(avutil|avcodec|avformat|avdevice|avfilter|swscale|swresample|postproc)\s)/;
  return lines
    .filter((line) => !banner.test(line))
    .slice(-count)
    .join('\n');
}
