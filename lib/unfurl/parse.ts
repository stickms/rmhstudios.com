/**
 * Link-unfurl parsing (B15) — pure, client-safe, no network.
 *
 * Split out of `unfurl.server.ts` so the precedence rules (og:* → twitter:* →
 * `<title>`) and the URL canonicalisation that keys the cache can be unit-tested
 * without a server, a socket, or a Redis.
 *
 * Two things here are load-bearing beyond "parse some HTML":
 *
 * 1. **Canonicalisation is the cache key.** A link posted 500 times is 500
 *    slightly different strings — trailing slash, `utm_*` tail, a `#anchor`,
 *    a capitalised host. Normalising all of those to one key is what turns 500
 *    outbound fetches into one.
 * 2. **The image is never handed to the browser raw.** `proxiedImageUrl` rewrites
 *    every unfurled image to our own `/api/image-proxy`, so rendering a preview
 *    cannot leak the viewer's IP to a third-party host or drop a mixed-content
 *    image into an https page.
 */

import { decodeNumericEntities } from '../html-entities';

/** The shape stored in the cache and returned to the client. */
export interface Unfurled {
  /** The canonical URL the metadata belongs to. */
  url: string;
  title: string | null;
  description: string | null;
  /** Always a same-origin `/api/image-proxy` path, never a third-party URL. */
  image: string | null;
  /** Display host (`og:site_name` when present, else the hostname). */
  site: string;
}

/** Raw metadata lifted out of a document, before proxying/normalisation. */
export interface ParsedMeta {
  title: string | null;
  description: string | null;
  image: string | null;
  siteName: string | null;
}

/**
 * Query parameters that identify a campaign/referrer rather than a document.
 * Stripping them is what makes the same article shared from four places one
 * cache entry instead of four.
 */
const TRACKING_PARAMS = [
  /^utm_/i,
  /^ga_/i,
  /^mc_/i,
  /^_hs/i,
  /^(fbclid|gclid|dclid|gbraid|wbraid|msclkid|igshid|mkt_tok|yclid|twclid|vero_id|s_kwcid)$/i,
  /^(ref|ref_src|ref_url|referrer|source)$/i,
];

function isTrackingParam(name: string): boolean {
  return TRACKING_PARAMS.some((re) => re.test(name));
}

/**
 * Normalise a user-supplied URL into the string used as the cache key.
 *
 * Returns `null` for anything that is not an absolute http(s) URL — the caller
 * treats that as "not unfurlable" rather than attempting a fetch. Note this does
 * NOT decide whether the URL is safe to fetch; that is `safeFetch`'s job and it
 * runs on every hop.
 */
export function canonicalizeUrl(raw: string): string | null {
  let url: URL;
  try {
    url = new URL(raw.trim());
  } catch {
    return null;
  }
  if (url.protocol !== 'https:' && url.protocol !== 'http:') return null;
  if (!url.hostname) return null;

  url.hash = '';
  url.username = '';
  url.password = '';
  url.hostname = url.hostname.toLowerCase();
  // The default port is implied; keeping it would key `:443` separately.
  if ((url.protocol === 'https:' && url.port === '443') || (url.protocol === 'http:' && url.port === '80')) {
    url.port = '';
  }

  const kept: [string, string][] = [];
  for (const [key, value] of url.searchParams) {
    if (!isTrackingParam(key)) kept.push([key, value]);
  }
  // Sorted so `?b=2&a=1` and `?a=1&b=2` are one key.
  kept.sort((a, b) => (a[0] === b[0] ? a[1].localeCompare(b[1]) : a[0].localeCompare(b[0])));
  url.search = '';
  for (const [key, value] of kept) url.searchParams.append(key, value);

  // "/" and "" are the same document; deeper paths keep their trailing slash
  // because some servers genuinely distinguish them.
  if (url.pathname === '/') url.pathname = '';

  return url.toString();
}

/** Display host for a URL (`example.com`), or an empty string if unparseable. */
export function hostOf(raw: string): string {
  try {
    return new URL(raw).hostname.replace(/^www\./i, '');
  } catch {
    return '';
  }
}

const NAMED_ENTITIES: Record<string, string> = {
  amp: '&',
  lt: '<',
  gt: '>',
  quot: '"',
  apos: "'",
  nbsp: ' ',
  '#39': "'",
};

/** Decode the handful of entities that actually appear in meta content. */
function decodeEntities(value: string): string {
  return value.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (match, body: string) => {
    const key = body.toLowerCase();
    if (key.startsWith('#')) return decodeNumericEntities(match);
    return NAMED_ENTITIES[key] ?? match;
  });
}

function clean(value: string | null | undefined): string | null {
  if (!value) return null;
  const text = decodeEntities(value).replace(/\s+/g, ' ').trim();
  return text.length > 0 ? text : null;
}

/**
 * Longest tag body we will look at. Real `<meta>`/`<link>` tags are a few hundred
 * bytes; anything longer is skipped rather than parsed.
 */
const MAX_TAG_BODY = 4096;

/** Whether `html` has `needle` (lowercase, starting with `<`) at `at`, ignoring case. */
function startsWithCI(html: string, at: number, needle: string): boolean {
  return html.slice(at, at + needle.length).toLowerCase() === needle;
}

/** First case-insensitive index of `needle` (lowercase, starting with `<`) at or after `from`, or -1. */
function indexOfCI(html: string, needle: string, from: number): number {
  let at = html.indexOf('<', from);
  while (at !== -1) {
    if (startsWithCI(html, at, needle)) return at;
    at = html.indexOf('<', at + 1);
  }
  return -1;
}

/**
 * The attribute text of every `<name ...>` tag, in document order.
 *
 * A forward-only `indexOf` scan, not a regex: `/<meta\b([^>]*)>/g` re-scans to the
 * end of the input for every unclosed `<meta`, which is quadratic on a hostile
 * page. Here each byte is visited a bounded number of times, and the scan stops
 * as soon as no `>` remains.
 */
function tagBodies(html: string, name: string): string[] {
  const open = `<${name}`;
  const out: string[] = [];
  let from = 0;
  for (;;) {
    const at = indexOfCI(html, open, from);
    if (at === -1) break;
    const after = at + open.length;
    // `\b` after the name: `<metadata>` is not a `<meta>`.
    if (after < html.length && /\w/.test(html[after])) {
      from = after;
      continue;
    }
    const gt = html.indexOf('>', after);
    if (gt === -1) break;
    from = gt + 1;
    if (gt - after > MAX_TAG_BODY) continue;
    out.push(html.slice(after, gt));
  }
  return out;
}

function isSpace(ch: string): boolean {
  return ch === ' ' || ch === '\t' || ch === '\n' || ch === '\r' || ch === '\f';
}

/**
 * Parse `name="value"`, `name='value'`, `name=value` and bare `name` attributes
 * in one forward pass. Names are lowercased; the first occurrence wins.
 */
function parseAttrs(body: string): Map<string, string> {
  const attrs = new Map<string, string>();
  const n = body.length;
  let i = 0;
  while (i < n) {
    while (i < n && (isSpace(body[i]) || body[i] === '/')) i++;
    const nameStart = i;
    while (i < n && !isSpace(body[i]) && body[i] !== '=' && body[i] !== '/' && body[i] !== '>') i++;
    const name = body.slice(nameStart, i).toLowerCase();
    if (!name) {
      // A stray `=`: skip it so the loop always advances.
      i++;
      continue;
    }
    while (i < n && isSpace(body[i])) i++;
    let value = '';
    if (body[i] === '=') {
      i++;
      while (i < n && isSpace(body[i])) i++;
      const quote = body[i];
      if (quote === '"' || quote === "'") {
        const end = body.indexOf(quote, i + 1);
        if (end === -1) break; // unterminated quote: the regex never matched these either
        value = body.slice(i + 1, end);
        i = end + 1;
      } else {
        const valueStart = i;
        while (i < n && !isSpace(body[i]) && body[i] !== '"' && body[i] !== "'" && body[i] !== '>') i++;
        value = body.slice(valueStart, i);
      }
    }
    if (!attrs.has(name)) attrs.set(name, value);
  }
  return attrs;
}

/**
 * All `<meta>` tags in the document, keyed by their lowercased `property`/`name`.
 * First occurrence wins — pages that repeat `og:image` list the primary first.
 */
function metaMap(html: string): Map<string, string> {
  const out = new Map<string, string>();
  for (const body of tagBodies(html, 'meta')) {
    const attrs = parseAttrs(body);
    const key = (attrs.get('property') ?? attrs.get('name') ?? attrs.get('itemprop') ?? '').trim().toLowerCase();
    const content = attrs.get('content');
    if (!key || content === undefined) continue;
    if (!out.has(key)) out.set(key, content);
  }
  return out;
}

/** The document `<title>`, if any. Linear: three `indexOf` scans, no lazy regex. */
function documentTitle(html: string): string | null {
  const open = indexOfCI(html, '<title', 0);
  if (open === -1) return null;
  const gt = html.indexOf('>', open + 6);
  if (gt === -1) return null;
  const close = indexOfCI(html, '</title>', gt + 1);
  if (close === -1) return null;
  return html.slice(gt + 1, close);
}

/**
 * Extract metadata with the documented precedence: `og:*` first (the standard
 * the publisher opted into), `twitter:*` next (the fallback most CMSes emit),
 * then the plain document `<title>` / `<meta name="description">`.
 */
export function parseOpenGraph(html: string): ParsedMeta {
  const meta = metaMap(html);
  const pick = (...keys: string[]): string | null => {
    for (const key of keys) {
      const value = clean(meta.get(key));
      if (value) return value;
    }
    return null;
  };

  return {
    title: pick('og:title', 'twitter:title') ?? clean(documentTitle(html)),
    description: pick('og:description', 'twitter:description', 'description'),
    image: pick('og:image:secure_url', 'og:image:url', 'og:image', 'twitter:image', 'twitter:image:src'),
    siteName: pick('og:site_name', 'application-name'),
  };
}

/**
 * The best icon a page declares, as an absolute URL, for a link card with no `og:image`.
 *
 * Preference: `apple-touch-icon` (a 180px PNG on nearly every site), then a PNG/SVG
 * `rel="icon"`. An `.ico` is skipped because the image proxy re-encodes through sharp, which
 * cannot read ICO; with nothing usable declared, the icon comes from Google's favicon service
 * (a PNG for any domain). The caller still proxies whatever this returns.
 */
export function siteIconUrl(html: string, pageUrl: string): string | null {
  let page: URL;
  try {
    page = new URL(pageUrl);
  } catch {
    return null;
  }
  let touch: string | null = null;
  let icon: string | null = null;
  for (const body of tagBodies(html, 'link')) {
    const attrs = parseAttrs(body);
    const rel = (attrs.get('rel') ?? '').toLowerCase().split(/\s+/);
    const href = clean(attrs.get('href'));
    if (!href) continue;
    let abs: URL;
    try {
      abs = new URL(href, page);
    } catch {
      continue;
    }
    if (abs.protocol !== 'https:' && abs.protocol !== 'http:') continue;
    if (!touch && (rel.includes('apple-touch-icon') || rel.includes('apple-touch-icon-precomposed'))) {
      touch = abs.toString();
    } else if (!icon && rel.includes('icon') && !/\.ico$/i.test(abs.pathname)) {
      icon = abs.toString();
    }
  }
  return touch ?? icon ?? `https://www.google.com/s2/favicons?domain=${encodeURIComponent(page.hostname)}&sz=64`;
}

/**
 * Rewrite an unfurled image to our own proxy.
 *
 * Returns `null` for anything that is not an absolute http(s) URL, including
 * `data:` — a data URI would be inlined into the response body, and a relative
 * path resolved against the wrong origin is a broken image at best.
 */
export function proxiedImageUrl(src: string | null, base?: string): string | null {
  if (!src) return null;
  let absolute: URL;
  try {
    absolute = base ? new URL(src, base) : new URL(src);
  } catch {
    return null;
  }
  if (absolute.protocol !== 'https:' && absolute.protocol !== 'http:') return null;
  return `/api/image-proxy?url=${encodeURIComponent(absolute.toString())}`;
}

/** Assemble the client-facing record from parsed metadata. */
export function buildUnfurled(canonicalUrl: string, meta: ParsedMeta): Unfurled {
  return {
    url: canonicalUrl,
    title: meta.title,
    description: meta.description,
    image: proxiedImageUrl(meta.image, canonicalUrl),
    site: meta.siteName ?? hostOf(canonicalUrl),
  };
}

/**
 * Titles a bot wall serves in place of the page (Cloudflare's interstitial, a CDN's refusal). A card that read one of
 * these would name the wall, not the page, so it is treated as no title at all and the fallbacks run.
 */
const WALL_TITLES = [
  /^just a moment\b/i,
  /^attention required/i,
  /^access denied\b/i,
  /^forbidden\b/i,
  /^403\b/,
  /^please wait\b/i,
  /^verifying you are human/i,
  /^are you a robot/i,
  /^security check/i,
];
export function isWallTitle(title: string | null | undefined): boolean {
  if (!title) return false;
  return WALL_TITLES.some((re) => re.test(title.trim()));
}

/** The JSON oEmbed endpoint a page declares (`<link rel="alternate" type="application/json+oembed">`), absolute. */
export function oembedEndpoint(html: string, pageUrl: string): string | null {
  for (const body of tagBodies(html, 'link')) {
    const attrs = parseAttrs(body);
    if ((attrs.get('type') ?? '').toLowerCase() !== 'application/json+oembed') continue;
    const href = clean(attrs.get('href'));
    if (!href) continue;
    try {
      const abs = new URL(href, pageUrl);
      if (abs.protocol === 'https:') return abs.toString();
    } catch {
      // A malformed href: keep looking.
    }
  }
  return null;
}

/**
 * Providers whose pages give a bot little or nothing (a script shell, a login wall) but who answer oEmbed for any public
 * URL: the card asks them directly when the page itself had no title.
 */
const OEMBED_PROVIDERS: ReadonlyArray<{ hosts: RegExp; endpoint: string }> = [
  { hosts: /(^|\.)(youtube\.com|youtu\.be)$/i, endpoint: 'https://www.youtube.com/oembed?format=json&url=' },
  { hosts: /(^|\.)vimeo\.com$/i, endpoint: 'https://vimeo.com/api/oembed.json?url=' },
  { hosts: /(^|\.)(x\.com|twitter\.com)$/i, endpoint: 'https://publish.twitter.com/oembed?omit_script=1&url=' },
  { hosts: /(^|\.)tiktok\.com$/i, endpoint: 'https://www.tiktok.com/oembed?url=' },
  { hosts: /(^|\.)open\.spotify\.com$/i, endpoint: 'https://open.spotify.com/oembed?url=' },
  { hosts: /(^|\.)soundcloud\.com$/i, endpoint: 'https://soundcloud.com/oembed?format=json&url=' },
  { hosts: /(^|\.)reddit\.com$/i, endpoint: 'https://www.reddit.com/oembed?url=' },
];
export function knownOembedEndpoint(pageUrl: string): string | null {
  let host: string;
  try {
    host = new URL(pageUrl).hostname;
  } catch {
    return null;
  }
  const provider = OEMBED_PROVIDERS.find((p) => p.hosts.test(host));
  return provider ? provider.endpoint + encodeURIComponent(pageUrl) : null;
}

/** The fields a link card can use from an oEmbed response. */
export function metaFromOembed(json: unknown): ParsedMeta {
  const o = (json && typeof json === 'object' ? json : {}) as Record<string, unknown>;
  const str = (v: unknown) => (typeof v === 'string' ? clean(v) : null);
  // A post (X, Reddit) has no title, only its HTML: the text of its first paragraph, without tags, is the card's line.
  const html = typeof o.html === 'string' ? o.html.slice(0, 16_384) : '';
  const open = indexOfCI(html, '<p', 0);
  const gt = open === -1 ? -1 : html.indexOf('>', open);
  const close = gt === -1 ? -1 : indexOfCI(html, '</p>', gt);
  const text = close === -1 ? null : clean(html.slice(gt + 1, close).replace(/<[^>]*>/g, ' '));
  const author = str(o.author_name);
  const title = str(o.title);
  return {
    title: title ?? author,
    description: title ? (author ?? text) : text,
    image: str(o.thumbnail_url),
    siteName: str(o.provider_name),
  };
}
