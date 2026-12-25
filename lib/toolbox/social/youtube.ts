/**
 * A YouTube video for the media downloader, read from the answer of YouTube's own player lookup. Pure and client-safe:
 * the visitor's own YouTube tab makes the request (`youtube-tab.ts`), because YouTube turns servers in data centres
 * away and lets no other site's page read it.
 */
import type { MediaItem, SocialPost } from './post';
import { firstPick, joinAddress, pickedStreams, repick, type AudioStream, type StreamChange, type StreamSet, type VideoStream } from './streams';

export type YouTubeFailure =
  /** No YouTube tab is connected, or the one that was is gone. */
  | 'tab'
  /** Private, or for signed-in viewers of a certain age: the lookup is made signed out. */
  | 'private'
  /** YouTube wants to see that the visitor is a person. */
  | 'check'
  /** Still being broadcast, or not started. */
  | 'live'
  /** Deleted, rented, for members, made for kids, or not shown in the visitor's country: YouTube's status is the same. */
  | 'withheld'
  | 'refused';

export class YouTubeError extends Error {
  constructor(readonly reason: YouTubeFailure) {
    super(reason);
  }
}

/**
 * The player the lookup asks as. Most of YouTube's players are now sent one mixed stream that only they can read; this
 * one is still sent an address for each track. When that changes, this is the thing to change: yt-dlp keeps the list of
 * players that work (`INNERTUBE_CLIENTS` in `yt_dlp/extractor/youtube/_base.py`; this one checked 2026-12-25). It is
 * sent from this page, so a new one reaches visitors without a new bookmark.
 */
const CLIENT = {
  clientName: 'VISIONOS',
  clientVersion: '1.02',
  deviceMake: 'Apple',
  deviceModel: 'RealityDevice17,1',
  osName: 'visionOS',
  osVersion: '26.5.23O471',
  // The reasons below are read in English.
  hl: 'en',
};

export function playerRequest(id: string, visitorData: string): { url: string; body: string } {
  return {
    url: '/youtubei/v1/player?prettyPrint=false',
    body: JSON.stringify({ context: { client: { ...CLIENT, ...(visitorData ? { visitorData } : {}) } }, videoId: id, contentCheckOk: true, racyCheckOk: true }),
  };
}

interface Format {
  url?: string;
  mimeType?: string;
  width?: number;
  height?: number;
  qualityLabel?: string;
  bitrate?: number;
  averageBitrate?: number;
  audioChannels?: number;
  contentLength?: string;
  drmFamilies?: unknown[];
  /** A second copy with its loudness evened out, or with louder voices. */
  isDrc?: boolean;
  isVb?: boolean;
  audioTrack?: { displayName?: string; audioIsDefault?: boolean };
}
interface PlayerAnswer {
  playabilityStatus?: { status?: string; reason?: string };
  videoDetails?: { videoId?: string; title?: string; author?: string; lengthSeconds?: string; isLive?: boolean; thumbnail?: { thumbnails?: { url?: string }[] } };
  streamingData?: { adaptiveFormats?: Format[] };
}

const VIDEO_CODECS: [RegExp, VideoStream['codec']][] = [
  [/avc1/, 'h264'],
  [/vp0?9/, 'vp9'],
  [/av01/, 'av1'],
];
const AUDIO_CODECS: [RegExp, AudioStream['codec']][] = [
  [/mp4a/, 'aac'],
  [/opus/, 'opus'],
];
const codecOf = <T>(codecs: [RegExp, T][], mime: string) => codecs.find(([pattern]) => pattern.test(mime))?.[1];
const CODEC_ORDER: VideoStream['codec'][] = ['h264', 'vp9', 'av1'];

function streamsOf(formats: Format[]): StreamSet {
  const video: (VideoStream & { fps: number })[] = [];
  const audio: (AudioStream & { main: boolean })[] = [];
  formats.forEach((f, i) => {
    const bytes = Number(f.contentLength);
    const mime = f.mimeType ?? '';
    if (!f.url?.startsWith('https://') || !(bytes > 0) || f.drmFamilies || f.isDrc || f.isVb) return;
    const base = { key: String(i), url: f.url, bytes };
    const picture = mime.startsWith('video/') && codecOf(VIDEO_CODECS, mime);
    const sound = mime.startsWith('audio/') && codecOf(AUDIO_CODECS, mime);
    if (picture) {
      const label = f.qualityLabel ?? `${f.height ?? '?'}p`;
      video.push({ ...base, codec: picture, label, width: f.width ?? null, height: f.height ?? null, fps: Number(/p(\d+)/.exec(label)?.[1] ?? 0) });
    } else if (sound) {
      const { audioTrack: track } = f;
      audio.push({ ...base, codec: sound, bitrate: f.averageBitrate ?? f.bitrate ?? 0, channels: f.audioChannels ?? 2, track: track?.displayName ?? null, main: track?.audioIsDefault ?? !track });
    }
  });
  const area = (v: VideoStream) => (v.width ?? 0) * (v.height ?? 0);
  video.sort((a, b) => area(b) - area(a) || b.fps - a.fps || CODEC_ORDER.indexOf(a.codec) - CODEC_ORDER.indexOf(b.codec));
  audio.sort((a, b) => Number(b.main) - Number(a.main) || (a.track ?? '').localeCompare(b.track ?? '') || b.bitrate - a.bitrate);
  return firstPick(
    video.map(({ fps: _, ...v }) => v),
    audio.map(({ main: _, ...a }) => a),
  );
}

/** The item with its picked tracks as the one file it is saved from. */
function withStreams(item: MediaItem, streams: StreamSet): MediaItem {
  const { video, audio } = pickedStreams(streams);
  const bytes = (video?.bytes ?? 0) + (audio?.bytes ?? 0);
  return {
    ...item,
    kind: video ? 'video' : 'audio',
    streams,
    sources: [{ url: joinAddress(streams), width: video?.width ?? null, height: video?.height ?? null, bytes, bitrate: null }],
  };
}

/** The item with other tracks or another container picked. */
export const pickStreams = (item: MediaItem, change: StreamChange): MediaItem => (item.streams ? withStreams(item, repick(item.streams, change)) : item);

/** The video in a player's answer, with the best-known tracks picked. Throws a {@link YouTubeError}. */
export function readPlayer(answer: unknown, id: string): SocialPost {
  const { playabilityStatus, videoDetails, streamingData } = (answer ?? {}) as PlayerAnswer;
  const why = playabilityStatus?.reason ?? '';
  switch (playabilityStatus?.status) {
    case 'OK':
      break;
    case 'LOGIN_REQUIRED':
      throw new YouTubeError(/not a bot/i.test(why) ? 'check' : 'private');
    case 'LIVE_STREAM_OFFLINE':
      throw new YouTubeError('live');
    case 'AGE_CHECK_REQUIRED':
    case 'AGE_VERIFICATION_REQUIRED':
      throw new YouTubeError('private');
    case 'ERROR':
    case 'UNPLAYABLE':
      throw new YouTubeError('withheld');
    default:
      throw new YouTubeError('refused');
  }
  if (videoDetails?.isLive) throw new YouTubeError('live');
  // YouTube answers a lookup it dislikes with some other video.
  if (videoDetails?.videoId !== id) throw new YouTubeError('refused');
  const streams = streamsOf(streamingData?.adaptiveFormats ?? []);
  if (streams.video.length + streams.audio.length === 0) throw new YouTubeError('refused');
  const thumb = videoDetails.thumbnail?.thumbnails?.at(-1)?.url;
  const item: MediaItem = { kind: 'video', thumb: thumb?.startsWith('https://') ? thumb : null, duration: Number(videoDetails.lengthSeconds) || null, alt: '', sources: [] };
  return {
    platform: 'youtube',
    id,
    url: `https://www.youtube.com/watch?v=${id}`,
    author: videoDetails.author ?? '',
    text: videoDetails.title ?? '',
    items: [withStreams(item, streams)],
    sound: null,
  };
}
