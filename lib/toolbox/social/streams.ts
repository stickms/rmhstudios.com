/**
 * A video whose picture and sound are separate files, as YouTube keeps them: which of each to take, and the kind of
 * file they are joined into. Joining copies both tracks as they are, so a container is offered only when it holds them.
 * Pure and client-safe.
 */
import type { TargetId } from '../convert/formats';

export interface VideoStream {
  key: string;
  url: string;
  codec: 'h264' | 'vp9' | 'av1';
  /** The platform's own name for the size: `1080p60`, `2160p HDR`. */
  label: string;
  width: number | null;
  height: number | null;
  bytes: number;
}

export interface AudioStream {
  key: string;
  url: string;
  codec: 'aac' | 'opus';
  /** Bits per second. */
  bitrate: number;
  /** 5.1 is six. */
  channels: number;
  /** The track's name when the video has several, such as dubs. */
  track: string | null;
  bytes: number;
}

/** What picture and sound can be joined into, or one of them saved alone as. Each is one of the converter's formats. */
export type Container = Extract<TargetId, 'mp4' | 'webm' | 'mkv' | 'm4a' | 'opus'>;

/** The tracks taken, by key; null leaves that one out. Never both. */
export interface StreamPick {
  video: string | null;
  audio: string | null;
  container: Container;
  /** The container the visitor chose, kept while it fits; null follows the tracks. */
  wanted: Container | null;
}

/** What can be changed about a pick. */
export type StreamChange = Partial<Pick<StreamPick, 'video' | 'audio' | 'container'>>;

export interface StreamSet {
  /** The largest first, and H.264 before the others at the same size. */
  video: VideoStream[];
  /** The main language first, then the highest bitrate. */
  audio: AudioStream[];
  pick: StreamPick;
}

/** The containers that hold these tracks as they are, the most widely played first. */
export function containersFor(video: VideoStream['codec'] | null, audio: AudioStream['codec'] | null): Container[] {
  if (!video) return audio === 'opus' ? ['opus'] : ['m4a'];
  if (audio === 'aac') return ['mp4', 'mkv'];
  if (video === 'h264') return audio === 'opus' ? ['mkv', 'mp4'] : ['mp4', 'mkv'];
  // Players that read VP9 or AV1 read WebM; Opus in an MP4 is where some stop.
  return audio === 'opus' ? ['webm', 'mkv', 'mp4'] : ['webm', 'mp4', 'mkv'];
}

export function pickedStreams({ video, audio, pick }: StreamSet): { video: VideoStream | null; audio: AudioStream | null } {
  return { video: video.find((v) => v.key === pick.video) ?? null, audio: audio.find((a) => a.key === pick.audio) ?? null };
}

/** The set with `change` made to its pick: one track is always taken, and the container always holds what is. */
export function repick(set: StreamSet, change: StreamChange): StreamSet {
  const pick = { ...set.pick, ...change, wanted: change.container ?? set.pick.wanted };
  if (pick.video === null && pick.audio === null) {
    // Leaving out the last track brings back the other.
    if (change.video === null) pick.audio = set.audio[0]?.key ?? null;
    else pick.video = set.video[0]?.key ?? null;
  }
  const next = pickedStreams({ ...set, pick });
  const fits = containersFor(next.video?.codec ?? null, next.audio?.codec ?? null);
  return { ...set, pick: { ...pick, container: pick.wanted && fits.includes(pick.wanted) ? pick.wanted : fits[0]! } };
}

/** The pick to start on: what plays everywhere, which is the largest H.264 picture with AAC sound, as an MP4. */
export function firstPick(video: VideoStream[], audio: AudioStream[]): StreamSet {
  const v = video.find((s) => s.codec === 'h264') ?? video[0];
  const main = audio.filter((s) => s.track === audio[0]?.track);
  const a = main.find((s) => s.codec === 'aac') ?? main[0];
  return repick({ video, audio, pick: { video: v?.key ?? null, audio: a?.key ?? null, container: 'mp4', wanted: null } }, {});
}

/** One track to fetch. */
export interface JoinPart {
  url: string;
  bytes: number;
  /** The extension its file is given to ffmpeg under. */
  ext: 'mp4' | 'webm';
}
export interface Join {
  video: JoinPart | null;
  audio: JoinPart | null;
  container: Container;
}

const SCHEME = 'joined:';

/** What to fetch and join, as one address, so an item of these is fetched by its address like any other. */
export function joinAddress(set: StreamSet): string {
  const { video, audio } = pickedStreams(set);
  const join: Join = {
    video: video && { url: video.url, bytes: video.bytes, ext: video.codec === 'vp9' ? 'webm' : 'mp4' },
    audio: audio && { url: audio.url, bytes: audio.bytes, ext: audio.codec === 'opus' ? 'webm' : 'mp4' },
    container: set.pick.container,
  };
  return SCHEME + JSON.stringify(join);
}

export function readJoinAddress(address: string): Join | null {
  return address.startsWith(SCHEME) ? (JSON.parse(address.slice(SCHEME.length)) as Join) : null;
}

/** The address of the picked sound alone (the main one when it was left out), or null when there is none. */
export function soundAddress(set: StreamSet): string | null {
  const audio = set.pick.audio ?? set.audio[0]?.key;
  return audio === undefined ? null : joinAddress(repick(set, { video: null, audio }));
}
