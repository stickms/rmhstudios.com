/**
 * The picture drawn for an emoji. The cards' own faces (`./fonts.server`) have none, so each is the Twemoji SVG for that
 * sequence as a `data:` URI, cached for a week (`cached()`: L1 + Redis, single-flight).
 *
 * Only emoji: cards use the site's own faces and nothing else, so a script they lack (CJK, Arabic, Devanagari, …) and
 * a symbol outside them draw as an empty box rather than send a request to a third party for a font.
 *
 * Every failure (timeout, 404, offline) answers "nothing": the glyph stays a box, and the card still renders. The
 * Twemoji fetch is the only network a card render can touch, and its input is characters, never a user-supplied URL.
 */

import { cached } from '@/lib/cached.server';

const TWEMOJI_BASE = 'https://cdn.jsdelivr.net/gh/jdecked/twemoji@17.0.3/assets/svg/';
const TIMEOUT_MS = 3_000;
const TTL_MS = 7 * 24 * 60 * 60 * 1000;
/** The longest real sequence is about 40 characters; don't build a cache key out of more. */
const MAX_SEQUENCE = 100;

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

/** The emoji's picture, or an empty string when there is none. Never throws. */
export async function emojiDataUri(emoji: string): Promise<string> {
  if (!emoji || emoji.length > MAX_SEQUENCE) return '';
  try {
    const svg = await cached(
      `og:twemoji:${twemojiFileName(emoji)}`,
      TTL_MS,
      async () => {
        const res = await fetchWithTimeout(`${TWEMOJI_BASE}${twemojiFileName(emoji)}.svg`);
        if (!res?.ok) return '';
        return res.text();
      },
      { shouldCache: (v) => v !== '' },
    );
    return svg ? `data:image/svg+xml;base64,${Buffer.from(svg).toString('base64')}` : '';
  } catch {
    return '';
  }
}
