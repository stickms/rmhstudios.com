/**
 * Looks a post up for the media downloader and opens its files. Server-only.
 *
 * Every request goes through `safeFetch`, held to the platform's own hosts on every redirect. It says who it is in its
 * user agent, sends no account and no key, and reads only what the platform (or, for X, FxTwitter's public API) shows a
 * signed-out reader: see `post.ts`.
 */
import { discardStream } from '@/lib/http-body.server';
import { redisGetJSON, redisSetJSON } from '@/lib/redis.server';
import { readBytesCapped, safeFetch, type SafeFetchOptions } from '@/lib/ssrf-guard.server';
import { linkKey, tiktokUrl, type SocialLink } from './links';
import { signMedia, type MediaRef } from './media-token.server';
import { SocialError, parseFxTweet, parseInstagramEmbed, parseTikTokPage, tiktokIdIn, withAddresses, type RawPost, type SocialPost } from './post';
import { socialMediaApi } from './social.contract';

export type Fetcher = (url: string, opts: SafeFetchOptions) => Promise<Response>;

const USER_AGENT = 'Mozilla/5.0 (compatible; RMHStudiosBot/1.0; +https://rmhstudios.com)';
const PAGE_TIMEOUT_MS = 10_000;
/** A TikTok page is about 450 KB and an Instagram embed about 200 KB. */
const MAX_PAGE_BYTES = 4 * 1024 * 1024;
/** Long enough that pasting a link again is free, short of the platforms' signed addresses running out. */
const CACHE_MS = 10 * 60 * 1000;

/** Where each platform keeps its files. A token's address must be on one of these, and so must every redirect. */
export const MEDIA_HOSTS = [
  'twimg.com',
  'cdninstagram.com',
  'fbcdn.net',
  'tiktok.com',
  'tiktokcdn.com',
  'tiktokcdn-us.com',
  'tiktokcdn-eu.com',
  'tiktokv.com',
  'tiktokv.us',
  'tiktokv.eu',
];

/**
 * The status for "the platform did not answer". Not a 502: Cloudflare, in front of this site, replaces the body of a
 * 502 or 504 with its own page, and the reason in it never reached the visitor.
 */
export const UPSTREAM_REFUSED = 424;

interface Page {
  status: number;
  text: string;
  cookies: string[];
}

async function page(fetcher: Fetcher, url: string, allowedHosts: string[]): Promise<Page> {
  let res: Response;
  let bytes: Buffer | null;
  try {
    res = await fetcher(url, {
      allowedHosts,
      timeoutMs: PAGE_TIMEOUT_MS,
      headers: { 'User-Agent': USER_AGENT, 'Accept-Language': 'en' },
    });
    bytes = await readBytesCapped(res, MAX_PAGE_BYTES);
  } catch (err) {
    throw new SocialError('refused', err instanceof Error ? `${err.name}: ${err.message}` : 'no answer');
  }
  if (!bytes || res.status === 429 || res.status >= 500) throw new SocialError('refused', bytes ? `HTTP ${res.status}` : 'page too large');
  return { status: res.status, text: bytes.toString('utf8'), cookies: res.headers.getSetCookie().map((c) => c.split(';')[0]!) };
}

async function tiktok(fetcher: Fetcher, link: SocialLink): Promise<RawPost> {
  const hosts = ['tiktok.com'];
  let answer = await page(fetcher, link.url, hosts);
  // A share link to a photo post lands on an address whose page has no data; the same number under /video/ has it.
  if (link.short && !answer.text.includes('"webapp.video-detail"')) {
    const id = tiktokIdIn(answer.text);
    if (!id) throw new SocialError('not-found');
    answer = await page(fetcher, tiktokUrl(id), hosts);
  }
  const post = parseTikTokPage(answer.text);
  const cookie = answer.cookies.find((c) => c.startsWith('tt_chain_token='));
  return cookie ? { ...post, cookie } : post;
}

/** The post behind a link, straight from its platform. Throws a {@link SocialError}. */
export async function fetchPost(link: SocialLink, fetcher: Fetcher = safeFetch): Promise<RawPost> {
  switch (link.platform) {
    case 'x': {
      const { text } = await page(fetcher, `https://api.fxtwitter.com/status/${link.id}`, ['fxtwitter.com']);
      let body: unknown;
      try {
        body = JSON.parse(text);
      } catch {
        throw new SocialError('refused');
      }
      return parseFxTweet(body, link.id);
    }
    case 'instagram': {
      const { status, text } = await page(fetcher, `${link.url}embed/captioned/`, ['instagram.com']);
      if (status === 404) throw new SocialError('not-found');
      return parseInstagramEmbed(text, link.id);
    }
    case 'tiktok':
      return tiktok(fetcher, link);
    case 'youtube':
      // YouTube turns this server away. The visitor's own browser looks the video up (`youtube-tab.ts`).
      throw new SocialError('unsupported');
  }
}

/** A post as the page gets it: each address replaced by this site's own, signed. The cookie stays inside the token. */
export function toWirePost({ cookie, ...post }: RawPost, now = Date.now()): SocialPost {
  return withAddresses(post, (url) => `${socialMediaApi.path}?t=${signMedia({ url, cookie }, now)}`);
}

const INSTAGRAM_FILES = ['cdninstagram.com', 'fbcdn.net'];

/**
 * This site's signed address for each Instagram file a visitor's own browser found, or null when one is not an
 * Instagram file. Only that platform needs it, so only its file servers are signed for.
 */
export function signInstagramFiles(urls: readonly string[]): string[] | null {
  const signed: string[] = [];
  for (const raw of urls) {
    const url = URL.canParse(raw) ? new URL(raw) : null;
    if (url?.protocol !== 'https:' || url.port !== '' || !INSTAGRAM_FILES.some((h) => url.hostname.endsWith(`.${h}`))) return null;
    signed.push(`${socialMediaApi.path}?t=${signMedia({ url: url.href })}`);
  }
  return signed;
}

/** {@link fetchPost}, remembered for ten minutes so a link pasted twice is looked up once. */
export async function resolvePost(link: SocialLink): Promise<SocialPost> {
  const key = `toolbox-social:v1:${linkKey(link)}`;
  let post = await redisGetJSON<RawPost>(key);
  if (!post) {
    try {
      post = await fetchPost(link);
    } catch (err) {
      // The visitor is told that the platform did not answer; this says what it did, with nothing about who asked.
      if (err instanceof SocialError && err.reason === 'refused') console.warn(`[toolbox-social] ${link.platform} refused: ${err.detail || 'a page with no post in it'}`);
      throw err;
    }
    await redisSetJSON(key, post, CACHE_MS);
  }
  return toWirePost(post);
}

/** The largest file passed on: an hour of X's 1080p, and about what a browser tab can hold twice. */
export const MAX_MEDIA_BYTES = 1024 * 1024 * 1024;
const MEDIA_TIMEOUT_MS = 15 * 60 * 1000;
const HEADERS_TIMEOUT_MS = 20_000;
/** Pictures (never SVG, which can carry a script), video and sound. */
const MEDIA_TYPE = /^(?:image\/(?:jpeg|png|webp|gif|avif|heic)|video\/(?:mp4|webm|quicktime)|audio\/[\w.+-]+)$/;

/** Counts what passes and breaks the stream off past the cap, for a file whose length was not given. */
function capped(maxBytes: number): TransformStream<Uint8Array, Uint8Array> {
  let total = 0;
  return new TransformStream({
    transform(chunk, controller) {
      total += chunk.byteLength;
      if (total > maxBytes) controller.error(new Error('Media is too large'));
      else controller.enqueue(chunk);
    },
  });
}

/** Stream one file through. A failure is a small JSON answer with a `reason`, like the post endpoint's. */
export async function openMedia(ref: MediaRef, signal: AbortSignal, fetcher: Fetcher = safeFetch): Promise<Response> {
  const fail = (error: string, reason: string, status: number) => Response.json({ error, reason }, { status });
  // `timeoutMs` bounds the whole file, which can be long; a server that never answers is given up on sooner.
  const stop = new AbortController();
  const timer = setTimeout(() => stop.abort(), HEADERS_TIMEOUT_MS);
  let res: Response;
  try {
    res = await fetcher(ref.url, {
      allowedHosts: MEDIA_HOSTS,
      timeoutMs: MEDIA_TIMEOUT_MS,
      signal: AbortSignal.any([signal, stop.signal]),
      headers: {
        'User-Agent': USER_AGENT,
        // TikTok's file servers answer only with the page's address and the cookie the page set.
        ...(ref.cookie ? { Referer: 'https://www.tiktok.com/', Cookie: ref.cookie } : {}),
      },
    });
  } catch {
    return fail('The file could not be fetched', 'refused', UPSTREAM_REFUSED);
  } finally {
    clearTimeout(timer);
  }
  const type = (res.headers.get('content-type') ?? '').split(';')[0]!.trim().toLowerCase();
  if (!res.ok || !res.body || !MEDIA_TYPE.test(type)) {
    await discardStream(res.body);
    return fail('The file could not be fetched', 'refused', UPSTREAM_REFUSED);
  }
  const length = res.headers.get('content-encoding') ? 0 : Number(res.headers.get('content-length')) || 0;
  if (length > MAX_MEDIA_BYTES) {
    await discardStream(res.body);
    return fail('The file is too large', 'too-large', 413);
  }
  return new Response(res.body.pipeThrough(capped(MAX_MEDIA_BYTES)), {
    headers: {
      'Content-Type': type,
      ...(length > 0 ? { 'Content-Length': String(length) } : {}),
      // The address is signed and goes stale, so a shared cache has nothing to gain from it.
      'Cache-Control': 'private, max-age=3600',
      'Content-Disposition': 'attachment',
      'Content-Security-Policy': "default-src 'none'; sandbox",
      'X-Content-Type-Options': 'nosniff',
    },
  });
}
