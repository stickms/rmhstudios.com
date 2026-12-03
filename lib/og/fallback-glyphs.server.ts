/**
 * What satori draws when the card's own faces (Geist, Geist Mono, DM Sans: `./fonts.server`) have no glyph.
 *
 * satori asks for the missing pieces through `loadAdditionalAsset(languageCode, segment)` once per render, with only
 * the characters it could not draw, and this answers it:
 *
 *  - `emoji` → the Twemoji SVG for that sequence, as a `data:` URI (satori draws an emoji as an image, which is also
 *    how it gets colour), cached for a week (`cached()`: L1 + Redis, single-flight);
 *  - anything else → nothing. Cards used to fetch a Noto face for the script from Google Fonts here; they now use
 *    only the site's own faces, so a script Geist lacks (CJK, Arabic, Devanagari, …) and symbols outside it draw as
 *    an empty box rather than send a request to a third party.
 *
 * Every failure (timeout, 404, offline) answers "nothing": the glyph stays a box, and the card still renders. The
 * Twemoji fetch is the only network a card render can touch, and its input is characters, never a user-supplied URL.
 */

import { cached } from '@/lib/cached.server';

const TWEMOJI_BASE = 'https://cdn.jsdelivr.net/gh/jdecked/twemoji@17.0.3/assets/svg/';
const TIMEOUT_MS = 3_000;
const TTL_MS = 7 * 24 * 60 * 60 * 1000;
/** A segment past this is not one word of a name or title; don't build a cache key out of it. */
const MAX_SEGMENT = 400;

/**
 * Twemoji's file name for an emoji: its code points in hex joined by `-`, with
 * the U+FE0F variation selector dropped unless the sequence has a ZWJ (the
 * library's own `grabTheRightIcon` rule).
 */
export function twemojiFileName(emoji: string): string {
  const text = emoji.includes('‍') ? emoji : emoji.replace(/️/g, '');
  return [...text].map((c) => c.codePointAt(0)!.toString(16)).join('-');
}

async function fetchWithTimeout(url: string): Promise<Response | null> {
  try {
    return await fetch(url, { signal: AbortSignal.timeout(TIMEOUT_MS) });
  } catch {
    return null;
  }
}

async function loadEmoji(segment: string): Promise<string> {
  const svg = await cached(
    `og:twemoji:${twemojiFileName(segment)}`,
    TTL_MS,
    async () => {
      const res = await fetchWithTimeout(`${TWEMOJI_BASE}${twemojiFileName(segment)}.svg`);
      if (!res?.ok) return '';
      return res.text();
    },
    { shouldCache: (v) => v !== '' },
  );
  return svg ? `data:image/svg+xml;base64,${Buffer.from(svg).toString('base64')}` : '';
}

/** satori's `loadAdditionalAsset`. Never throws: a failure leaves the glyph undrawn. */
export async function loadFallbackAsset(languageCode: string, segment: string): Promise<string | []> {
  if (!segment || segment.length > MAX_SEGMENT) return [];
  try {
    // An empty string would be drawn as an image with no source; "no fonts" leaves the box.
    if (languageCode === 'emoji') return (await loadEmoji(segment)) || [];
    return [];
  } catch {
    return [];
  }
}
