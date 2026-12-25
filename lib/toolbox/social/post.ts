/**
 * What a post holds, read from what each platform publishes about it. Pure: a page or a JSON answer in, a {@link
 * RawPost} out, so the toolbox suite tests it without the network (`resolve.server.ts` does the fetching).
 *
 * - X: the answer of FxTwitter's public API, because X publishes no media addresses to a signed-out reader.
 * - Instagram: the page of its public embed (`/p/<code>/embed/captioned/`), the one other sites show a post with.
 * - TikTok: the data in the post's own public page.
 * - YouTube: not here. The visitor's own browser asks for it (`youtube.ts`).
 *
 * Only public posts can be read this way. Nothing here signs in, and a private post is reported as one.
 */
import type { SocialPlatform } from './links';
import type { StreamSet } from './streams';

/** `audio` is a video saved for its sound alone. */
export type MediaKind = 'photo' | 'video' | 'gif' | 'audio';

/** One size of an item. `U` is where it is: the platform's address on the server, this site's to the page. */
export interface MediaSource {
  url: string;
  width: number | null;
  height: number | null;
  bytes: number | null;
  /** Bits per second, when the platform says. */
  bitrate: number | null;
  /** H.265, which some devices and editors do not open. */
  hevc?: boolean;
}

export interface MediaItem {
  kind: MediaKind;
  thumb: string | null;
  /** Seconds. */
  duration: number | null;
  alt: string;
  /** The most playable and largest first; empty when the platform keeps the file to its own app. */
  sources: MediaSource[];
  /** Set where picture and sound are separate files to choose from (YouTube). `sources` is then the one pick of them. */
  streams?: StreamSet;
}

/** The music on a post. `url` is null when the platform names the song and keeps the file. */
export interface PostSound {
  title: string;
  artist: string;
  duration: number | null;
  url: string | null;
}

export interface SocialPost {
  platform: SocialPlatform;
  id: string;
  /** The post's own address. */
  url: string;
  author: string;
  text: string;
  items: MediaItem[];
  sound: PostSound | null;
}

/** A post as the server holds it, with the cookie TikTok's file servers ask for (any visitor is given one). */
export interface RawPost extends SocialPost {
  cookie?: string;
}

export type SocialFailure =
  /** Deleted, or never there. */
  | 'not-found'
  /** Private, or behind a sign-in. */
  | 'private'
  | 'no-media'
  /** The platform answered with something else (a check for robots, a changed page), or not at all. */
  | 'refused'
  | 'unsupported';

export class SocialError extends Error {
  constructor(
    readonly reason: SocialFailure,
    /** For the server's log: what came back instead of a post. */
    readonly detail = '',
  ) {
    super(reason);
  }
}

/** The same post with every media address passed through `own`. */
export function withAddresses(post: SocialPost, own: (url: string) => string): SocialPost {
  return {
    ...post,
    items: post.items.map((item) => ({
      ...item,
      thumb: item.thumb && own(item.thumb),
      sources: item.sources.map((source) => ({ ...source, url: own(source.url) })),
    })),
    sound: post.sound && { ...post.sound, url: post.sound.url && own(post.sound.url) },
  };
}

type Json = Record<string, unknown>;
const obj = (v: unknown): Json => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Json) : {});
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
const str = (v: unknown): string => (typeof v === 'string' ? v : '');
const link = (v: unknown): string => (str(v).startsWith('https://') ? str(v) : '');
/** A positive number, from a number or a numeric string. */
const num = (v: unknown): number | null => {
  const n = typeof v === 'string' && v !== '' ? Number(v) : v;
  return typeof n === 'number' && Number.isFinite(n) && n > 0 ? n : null;
};

const area = (s: MediaSource) => (s.width ?? 0) * (s.height ?? 0);
/** H.264 before H.265, then the larger picture, then the higher bitrate. */
const byPlayableSize = (a: MediaSource, b: MediaSource) =>
  Number(a.hevc ?? false) - Number(b.hevc ?? false) || area(b) - area(a) || (b.bitrate ?? 0) - (a.bitrate ?? 0);

/** An answer from `api.fxtwitter.com/status/<id>`. */
export function parseFxTweet(body: unknown, id: string): RawPost {
  const root = obj(body);
  if (root.code === 401) throw new SocialError('private');
  if (root.code === 404) throw new SocialError('not-found');
  const tweet = obj(root.tweet);
  if (root.code !== 200 || !str(tweet.id)) throw new SocialError('refused');
  const items: MediaItem[] = [];
  for (const entry of list(obj(tweet.media).all)) {
    const m = obj(entry);
    const url = link(m.url);
    const alt = str(m.altText);
    if (m.type === 'photo' && url) {
      const full = { url, width: num(m.width), height: num(m.height), bytes: null, bitrate: null };
      items.push({ kind: 'photo', thumb: withParam(url, 'name', 'small'), duration: null, alt, sources: [full] });
    } else if (m.type === 'video' || m.type === 'gif') {
      const sources = list(m.formats)
        .map(obj)
        .filter((f) => f.container === 'mp4' && link(f.url))
        .map((f): MediaSource => {
          const size = /\/(\d{2,5})x(\d{2,5})\//.exec(str(f.url));
          return { url: str(f.url), width: num(size?.[1]), height: num(size?.[2]), bytes: null, bitrate: num(f.bitrate), hevc: f.codec === 'hevc' };
        })
        .sort(byPlayableSize);
      if (sources.length === 0 && url && !url.includes('.m3u8')) {
        sources.push({ url, width: num(m.width), height: num(m.height), bytes: null, bitrate: null });
      }
      items.push({ kind: m.type, thumb: link(m.thumbnail_url) || null, duration: num(m.duration), alt, sources });
    }
  }
  const author = str(obj(tweet.author).screen_name);
  return finish({ platform: 'x', id, url: `https://x.com/${author || 'i'}/status/${id}`, author, text: str(tweet.text), items, sound: null });
}

function withParam(url: string, name: string, value: string): string {
  const u = new URL(url);
  u.searchParams.set(name, value);
  return u.href;
}

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" };
export function decodeEntities(text: string): string {
  return text.replace(/&(?:#(\d{1,7})|#x([0-9a-f]{1,6})|(\w{2,6}));/gi, (whole, dec?: string, hex?: string, name?: string) => {
    if (name) return ENTITIES[name.toLowerCase()] ?? whole;
    const code = dec ? Number(dec) : Number.parseInt(hex ?? '', 16);
    return code <= 0x10ffff ? String.fromCodePoint(code) : whole;
  });
}

/** The JSON string that follows `"key":` in a page, read to its closing quote; null when the key is absent or null. */
function jsonStringAfter(html: string, key: string): string | null {
  const at = html.indexOf(`"${key}":"`);
  if (at === -1) return null;
  const start = at + key.length + 3;
  let end = start + 1;
  while (end < html.length && html[end] !== '"') end += html[end] === '\\' ? 2 : 1;
  return parseJson(html.slice(start, end + 1), str) || null;
}

function parseJson<T>(text: string, read: (value: unknown) => T): T | null {
  try {
    return read(JSON.parse(text));
  } catch {
    return null;
  }
}

function instagramItem(node: Json): MediaItem {
  const video = node.is_video === true;
  const size = obj(node.dimensions);
  const resources = list(node.display_resources)
    .map(obj)
    .map((r): MediaSource => ({ url: link(r.src), width: num(r.config_width), height: num(r.config_height), bytes: null, bitrate: null }))
    .filter((r) => r.url);
  const display = link(node.display_url);
  // The list also holds square crops, so a smaller copy counts only when it has the picture's own shape.
  const ratio = (num(size.width) ?? 1) / (num(size.height) ?? 1);
  const sameShape = resources.filter((r) => Math.abs((r.width ?? 1) / (r.height ?? 1) - ratio) < 0.02);
  const thumb = sameShape.filter((r) => (r.width ?? 0) >= 320).sort((a, b) => area(a) - area(b))[0]?.url ?? display;
  const full = video ? link(node.video_url) : display;
  return {
    kind: video ? 'video' : 'photo',
    thumb: thumb || null,
    duration: num(node.video_duration),
    alt: str(node.accessibility_caption),
    sources: full ? [{ url: full, width: num(size.width), height: num(size.height), bytes: null, bitrate: null }] : [],
  };
}

/**
 * The post's code when `text` is the source of an Instagram embed page, else null. Instagram turns some servers away,
 * and lets no other site's script read the page, so a visitor can open it and paste its source.
 */
export function instagramPageCode(text: string): string | null {
  if (!text.includes('contextJSON') && !text.includes('EmbeddedMediaImage')) return null;
  return /instagram\.com\\*\/(?:p|reel|tv)\\*\/([\w-]{5,64})/.exec(text)?.[1] ?? null;
}

/** The page at `instagram.com/p/<code>/embed/captioned/`. */
export function parseInstagramEmbed(html: string, code: string): RawPost {
  const url = `https://www.instagram.com/p/${code}/`;
  const context = jsonStringAfter(html, 'contextJSON');
  const data = context ? obj(parseJson(context, obj)?.gql_data) : {};
  const media = obj(data.shortcode_media ?? data.xdt_shortcode_media);
  if (str(media.shortcode)) {
    const children = list(obj(media.edge_sidecar_to_children).edges).map((edge) => obj(obj(edge).node));
    const music = obj(media.clips_music_attribution_info);
    const caption = obj(obj(list(obj(media.edge_media_to_caption).edges)[0]).node);
    return finish({
      platform: 'instagram',
      id: code,
      url,
      author: str(obj(media.owner).username),
      text: str(caption.text),
      items: (children.length > 0 ? children : [media]).map(instagramItem),
      sound: str(music.song_name) ? { title: str(music.song_name), artist: str(music.artist_name), duration: null, url: null } : null,
    });
  }
  // A single picture comes as plain markup with no data beside it, so its size is not known here.
  const image = /class="EmbeddedMediaImage"[^>]*>/.exec(html)?.[0];
  const type = /data-media-type="(\w+)"/.exec(html)?.[1];
  if (!image) {
    // The embed answers "may be broken, or removed" the same way for a deleted post and a private one.
    if (html.includes('contextJSON') || html.includes('EmbedIsBroken')) throw new SocialError('not-found');
    throw new SocialError('refused');
  }
  if (type && type !== 'GraphImage') throw new SocialError('refused');
  const attr = (name: string) => decodeEntities(new RegExp(`\\s${name}="([^"]*)"`).exec(image)?.[1] ?? '');
  const src = link(attr('src'));
  const text = /class="Caption">([\s\S]*?)<div class="CaptionComments"/.exec(html)?.[1] ?? '';
  return finish({
    platform: 'instagram',
    id: code,
    url,
    author: decodeEntities(/class="UsernameText"[^>]*>([^<]*)</.exec(html)?.[1] ?? ''),
    text: decodeEntities(text.replace(/<a class="CaptionUsername"[^>]*>[^<]*<\/a>/, '').replace(/<br\s*\/?>/g, '\n').replace(/<[^>]*>/g, '')).trim(),
    items: src ? [{ kind: 'photo', thumb: src, duration: null, alt: '', sources: [{ url: src, width: null, height: null, bytes: null, bitrate: null }] }] : [],
    sound: null,
  });
}

const TIKTOK_DATA = '<script id="__UNIVERSAL_DATA_FOR_REHYDRATION__"';
/** Answers TikTok gives in place of a post: private, friends only, and an account that is private. */
const TIKTOK_PRIVATE: ReadonlySet<unknown> = new Set([10216, 10222, 10101, 10231]);

/** The post in a TikTok page. */
export function parseTikTokPage(html: string): RawPost {
  const at = html.indexOf(TIKTOK_DATA);
  const from = html.indexOf('>', at) + 1;
  const scope = at === -1 ? null : parseJson(html.slice(from, html.indexOf('</script>', from)), (v) => obj(obj(v).__DEFAULT_SCOPE__));
  const detail = obj(scope?.['webapp.video-detail']);
  if (TIKTOK_PRIVATE.has(detail.statusCode)) throw new SocialError('private');
  if (typeof detail.statusCode === 'number' && detail.statusCode !== 0) throw new SocialError('not-found');
  const post = obj(obj(detail.itemInfo).itemStruct);
  const id = str(post.id);
  if (!id) throw new SocialError('refused');
  if (post.privateItem === true || post.secret === true) throw new SocialError('private');

  const items: MediaItem[] = [];
  for (const entry of list(obj(post.imagePost).images)) {
    const image = obj(entry);
    const url = list(obj(image.imageURL).urlList).map(link).find(Boolean);
    const source = url ? [{ url, width: num(image.imageWidth), height: num(image.imageHeight), bytes: null, bitrate: null }] : [];
    items.push({ kind: 'photo', thumb: url ?? null, duration: null, alt: '', sources: source });
  }
  const video = obj(post.video);
  if (items.length === 0 && (video.playAddr || list(video.bitrateInfo).length > 0)) {
    const sources = list(video.bitrateInfo)
      .map(obj)
      .map((b): MediaSource => {
        const play = obj(b.PlayAddr);
        return {
          url: list(play.UrlList).map(link).find(Boolean) ?? '',
          width: num(play.Width),
          height: num(play.Height),
          bytes: num(play.DataSize),
          bitrate: num(b.Bitrate),
          hevc: /h265|hevc|bvc/i.test(str(b.CodecType)),
        };
      })
      .filter((s) => s.url)
      .sort(byPlayableSize);
    const play = link(video.playAddr);
    if (sources.length === 0 && play) sources.push({ url: play, width: num(video.width), height: num(video.height), bytes: null, bitrate: num(video.bitrate) });
    items.push({ kind: 'video', thumb: link(video.cover) || null, duration: num(video.duration), alt: '', sources });
  }
  const music = obj(post.music);
  const sound = link(music.playUrl);
  const author = str(obj(post.author).uniqueId);
  return finish({
    platform: 'tiktok',
    id,
    url: `https://www.tiktok.com/@${author || '_'}/${obj(post.imagePost).images ? 'photo' : 'video'}/${id}`,
    author,
    text: str(post.desc),
    items,
    sound: str(music.title) || sound ? { title: str(music.title), artist: str(music.authorName), duration: num(music.duration), url: sound || null } : null,
  });
}

/** The post number in a TikTok page that came without its data, which is how a photo post's own address answers. */
export function tiktokIdIn(html: string): string | null {
  return /\/(?:photo|video)\/(\d{6,25})(?!\d)/.exec(html)?.[1] ?? null;
}

function finish(post: RawPost): RawPost {
  if (post.items.length === 0) throw new SocialError('no-media');
  return post;
}
