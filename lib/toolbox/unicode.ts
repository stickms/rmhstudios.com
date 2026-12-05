/** Inspect text as Unicode: code points, encodings, character classes and normalisation. */

export type Category = 'letter' | 'mark' | 'number' | 'punctuation' | 'symbol' | 'separator' | 'control' | 'other';

export function categoryOf(ch: string): Category {
  if (/^\p{L}$/u.test(ch)) return 'letter';
  if (/^\p{M}$/u.test(ch)) return 'mark';
  if (/^\p{N}$/u.test(ch)) return 'number';
  if (/^\p{P}$/u.test(ch)) return 'punctuation';
  if (/^\p{S}$/u.test(ch)) return 'symbol';
  if (/^\p{Z}$/u.test(ch)) return 'separator';
  if (/^\p{Cc}$/u.test(ch)) return 'control';
  return 'other';
}

export interface CodePointInfo {
  char: string;
  codePoint: number;
  /** `U+1F600`. */
  hex: string;
  utf8: string;
  utf16: string;
  entity: string;
  category: Category;
}

const utf8 = new TextEncoder();

export function inspectCodePoints(text: string, limit = 500): { items: CodePointInfo[]; truncated: boolean; total: number } {
  const all = [...text];
  const items = all.slice(0, limit).map((char): CodePointInfo => {
    const codePoint = char.codePointAt(0) as number;
    const units: string[] = [];
    for (let i = 0; i < char.length; i++) units.push(char.charCodeAt(i).toString(16).toUpperCase().padStart(4, '0'));
    return {
      char,
      codePoint,
      hex: `U+${codePoint.toString(16).toUpperCase().padStart(4, '0')}`,
      utf8: [...utf8.encode(char)].map((b) => b.toString(16).toUpperCase().padStart(2, '0')).join(' '),
      utf16: units.join(' '),
      entity: `&#${codePoint};`,
      category: categoryOf(char),
    };
  });
  return { items, truncated: all.length > limit, total: all.length };
}

export interface TextSizes {
  codePoints: number;
  /** User-perceived characters: an emoji with a skin tone, or a letter with an accent, counts as one. */
  graphemes: number;
  utf8Bytes: number;
  utf16Units: number;
}

export function textSizes(text: string): TextSizes {
  const graphemes =
    typeof Intl !== 'undefined' && 'Segmenter' in Intl
      ? [...new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(text)].length
      : [...text].length;
  return { codePoints: [...text].length, graphemes, utf8Bytes: utf8.encode(text).length, utf16Units: text.length };
}

export type NormalForm = 'NFC' | 'NFD' | 'NFKC' | 'NFKD';
export const NORMAL_FORMS: readonly NormalForm[] = ['NFC', 'NFD', 'NFKC', 'NFKD'];

export const normalizeText = (text: string, form: NormalForm): string => text.normalize(form);

/** Parse `U+1F600`, `1F600`, `0x1F600` or `&#128512;` to a character, or null. */
export function charFromCode(input: string): string | null {
  const s = input.trim();
  let cp: number;
  const dec = /^&#(\d+);?$/.exec(s);
  const hex = /^(?:U\+|0x|&#x)?([0-9a-f]{1,6});?$/i.exec(s);
  if (dec) cp = Number(dec[1]);
  else if (hex) cp = Number.parseInt(hex[1] as string, 16);
  else return null;
  return cp >= 0 && cp <= 0x10ffff && !(cp >= 0xd800 && cp <= 0xdfff) ? String.fromCodePoint(cp) : null;
}
