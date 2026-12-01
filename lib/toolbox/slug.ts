/** Slugs and title case. */

export interface SlugOptions {
  separator: '-' | '_' | '.';
  maxLength: number;
  lowercase: boolean;
}

export function slugify(text: string, { separator, maxLength, lowercase }: SlugOptions = { separator: '-', maxLength: 0, lowercase: true }): string {
  const sep = separator.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  let s = text
    .normalize('NFKD')
    .replace(/\p{M}+/gu, '')
    .replace(/ß/g, 'ss')
    .replace(/[æÆ]/g, 'ae')
    .replace(/[œŒ]/g, 'oe')
    .replace(/[øØ]/g, 'o')
    .replace(/[đĐ]/g, 'd')
    .replace(/[łŁ]/g, 'l')
    .replace(/['’`]/g, '');
  if (lowercase) s = s.toLowerCase();
  s = s.replace(/[^\p{L}\p{N}]+/gu, separator).replace(new RegExp(`^${sep}+|${sep}+$`, 'g'), '');
  if (maxLength > 0 && s.length > maxLength) {
    s = s.slice(0, maxLength);
    // Cut at a separator when one is near the end, so a word is not left in half.
    const last = s.lastIndexOf(separator);
    if (last > maxLength * 0.6) s = s.slice(0, last);
    s = s.replace(new RegExp(`${sep}+$`), '');
  }
  return s;
}

export type TitleStyle = 'ap' | 'all' | 'sentence';

const SMALL = new Set(['a', 'an', 'and', 'as', 'at', 'but', 'by', 'en', 'for', 'if', 'in', 'nor', 'of', 'on', 'or', 'per', 'the', 'to', 'v', 'vs', 'via', 'up']);

const capWord = (w: string) => (w.length === 0 ? w : w.charAt(0).toUpperCase() + w.slice(1).toLowerCase());

/** Title case by AP-like rules (small words stay lower, first and last always capitalised), every word, or sentence case. */
export function titleCase(text: string, style: TitleStyle): string {
  const lower = text.toLowerCase();
  if (style === 'sentence') {
    return lower.replace(/(^\s*|[.!?]\s+)(\p{L})/gu, (_, lead: string, ch: string) => lead + ch.toUpperCase());
  }
  const parts = lower.split(/(\s+)/);
  const wordIndexes = parts.map((p, i) => (/\S/.test(p) ? i : -1)).filter((i) => i >= 0);
  const first = wordIndexes[0];
  const last = wordIndexes[wordIndexes.length - 1];
  return parts
    .map((part, i) => {
      if (!/\S/.test(part)) return part;
      // Capitalise each piece of a hyphenated word, and the word after a colon.
      const pieces = part.split(/(-)/).map((piece) => {
        if (style === 'all') return capWord(piece);
        const bare = piece.replace(/[^\p{L}\p{N}']/gu, '');
        return i === first || i === last || !SMALL.has(bare) ? capWord(piece) : piece;
      });
      return pieces.join('');
    })
    .join('')
    .replace(/(:\s+)(\p{L})/gu, (_, colon: string, ch: string) => colon + ch.toUpperCase());
}
