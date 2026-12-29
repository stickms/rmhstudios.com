/** Sets a line of text: which font draws each word, and where. The editor shows it and the file is written from it. */
import type { TextItem } from './edits';
import type { OwnGlyph } from './lines';
import type { TrueType } from './ttf';

export interface Piece {
  /** Drawn with a font of the file, one of the editor's, or by the browser into a picture. */
  by: 'own' | 'font' | 'browser';
  text: string;
  /** From the start of the line, in ems before `stretch`. */
  x: number;
  width: number;
  /** For `own`. */
  letters: readonly OwnGlyph[];
}

/** Letters that change with their neighbours, or stack, or are read from the right: only a browser sets them. */
const NEEDS_SHAPING = /[\p{M}\p{Script=Arabic}\p{Script=Hebrew}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Devanagari}\p{Script=Bengali}\p{Script=Gurmukhi}\p{Script=Gujarati}\p{Script=Oriya}\p{Script=Tamil}\p{Script=Telugu}\p{Script=Kannada}\p{Script=Malayalam}\p{Script=Sinhala}\p{Script=Thai}\p{Script=Lao}\p{Script=Tibetan}\p{Script=Myanmar}\p{Script=Khmer}]/u;

/** A ligature stands for up to this many characters. */
const LONGEST = 3;

function ownLetters(word: string, face: ReadonlyMap<string, OwnGlyph>): OwnGlyph[] | null {
  const characters = Array.from(word);
  const out: OwnGlyph[] = [];
  for (let i = 0; i < characters.length; ) {
    let length = Math.min(LONGEST, characters.length - i);
    while (length > 0 && !face.has(characters.slice(i, i + length).join(''))) length--;
    if (!length) return null;
    out.push(face.get(characters.slice(i, i + length).join(''))!);
    i += length;
  }
  return out;
}

export interface Fonts {
  font: TrueType;
  own: ReadonlyMap<string, OwnGlyph> | null;
  /** The width of text in ems as the browser sets it. */
  measure: (text: string) => number;
}

export function layLine(line: string, { font, own, measure }: Fonts, item: Pick<TextItem, 'tracking' | 'wordGap'>): { pieces: Piece[]; width: number } {
  const text = line.replace(/\t/g, '    ').normalize('NFC');
  const known = (word: string) => Array.from(word).every((c) => font.glyph(c) !== 0);
  const words = text.split(' ');
  const set = words.map((word) => ({ word, letters: own && ownLetters(word, own) }));
  if (NEEDS_SHAPING.test(text) || set.some((w) => !w.letters && !known(w.word))) {
    const width = measure(text);
    return { pieces: text.trim() ? [{ by: 'browser', text, x: 0, width, letters: [] }] : [], width };
  }
  const gap = item.wordGap ?? font.advance(font.glyph(' ')) + item.tracking;
  const pieces: Piece[] = [];
  let x = 0;
  set.forEach(({ word, letters }, i) => {
    if (i > 0) x += gap;
    if (!word) return;
    const advances = letters ? letters.map((l) => l.advance) : Array.from(word, (c) => font.advance(font.glyph(c)));
    const width = advances.reduce((n, a) => n + a, 0) + item.tracking * (advances.length - 1);
    pieces.push({ by: letters ? 'own' : 'font', text: word, x, width, letters: letters ?? [] });
    x += width;
  });
  return { pieces, width: x };
}
