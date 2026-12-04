/**
 * Text helpers the margin marks share (Sprint 16, 08): the direction of a string, where it is anchored, how wide it
 * draws and how a time reads. Pure and framework-free, so the rulers, the callouts and their tests use them as they are.
 *
 * A name drawn into an SVG `<text>` is member text: it carries the direction of its own first strong character, not the
 * page's (the SVG counterpart of `dir="auto"` / `<bdi>`; validation V-14).
 */

export type TextDir = 'ltr' | 'rtl';

const RTL_LETTER = /[֐-ࣿיִ-﷿ﹰ-﻿\u{10800}-\u{10FFF}\u{1E800}-\u{1EFFF}]/u;
const LETTER = /\p{L}/u;
const WIDE = /[ᄀ-ᅟ⺀-꓏가-힣豈-﫿︰-﹯＀-｠\u{20000}-\u{3FFFD}]/u;

/** The direction of the first strong (letter) character; digits, punctuation and marks are weak and skipped. */
export function firstStrongDirection(text: string, fallback: TextDir = 'ltr'): TextDir {
  for (const ch of text) {
    if (!LETTER.test(ch)) continue;
    return RTL_LETTER.test(ch) ? 'rtl' : 'ltr';
  }
  return fallback;
}

/** SVG `text-anchor` follows the text's own direction: which one puts a string against its physical left or right. */
export function anchorFor(align: 'left' | 'right', dir: TextDir): 'start' | 'end' {
  return (align === 'left') === (dir === 'ltr') ? 'start' : 'end';
}

/** An estimate of a string's drawn width in px (the browser has no measuring pass here): wide scripts a full em. */
export function textWidth(text: string, size: number, mono = false): number {
  let w = 0;
  for (const ch of text) w += WIDE.test(ch) ? size : size * (mono ? 0.6 : 0.58);
  return w;
}

/** The longest prefix of `text` that fits `max` px, with an ellipsis when it was cut; '' when not even one glyph fits. */
export function fitText(text: string, max: number, size: number, mono = false): string {
  if (textWidth(text, size, mono) <= max) return text;
  const room = max - textWidth('…', size, mono);
  let out = '';
  let w = 0;
  for (const ch of text) {
    const cw = textWidth(ch, size, mono);
    if (w + cw > room) break;
    out += ch;
    w += cw;
  }
  return out === '' ? '' : `${out.trimEnd()}…`;
}

const UNITS: ReadonlyArray<readonly [Intl.RelativeTimeFormatUnit, number]> = [
  ['year', 31536000],
  ['month', 2592000],
  ['week', 604800],
  ['day', 86400],
  ['hour', 3600],
  ['minute', 60],
];

/** One formatter per language: the callouts ask for a time on every frame they are drawn in. */
const formatters = new Map<string, Intl.RelativeTimeFormat>();

/** "2 hr. ago" in the page's language; the callout's time, short. '' when Intl cannot say it. */
export function relativeTime(then: number, now: number, locale: string | undefined): string {
  try {
    let rtf = formatters.get(locale ?? '');
    if (!rtf) {
      rtf = new Intl.RelativeTimeFormat(locale, { numeric: 'auto', style: 'narrow' });
      formatters.set(locale ?? '', rtf);
    }
    const seconds = Math.round((then - now) / 1000);
    const abs = Math.abs(seconds);
    for (const [unit, size] of UNITS) {
      if (abs >= size) return rtf.format(Math.trunc(seconds / size), unit);
    }
    return rtf.format(0, 'second');
  } catch {
    return '';
  }
}
