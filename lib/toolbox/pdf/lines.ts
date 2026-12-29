/** Puts a page's letters together into the pieces of lines a person sees and would change. */
import { PDFDict, PDFName, PDFNumber, PDFRef, type PDFContext, type PDFObject } from '@cantoo/pdf-lib';
import { lookup, type Content, type Glyph } from './content';
import { isRtl, turnRtl } from './direction';
import type { Point } from './geometry';

/** The page's visible part. `left` and `top` are where it is in the file's own points, whose y goes up. */
export interface Frame {
  left: number;
  top: number;
  width: number;
  height: number;
}
/** To points from the frame's top left, y down, which is how the editor counts, and back. */
export const toFrame = (f: Frame, p: Point): Point => ({ x: p.x - f.left, y: f.top - p.y });
export const fromFrame = (f: Frame, p: Point): Point => ({ x: p.x + f.left, y: f.top - p.y });

export type Family = 'sans' | 'serif' | 'mono';
export interface Style {
  /** The font's name in the file, without the tag that marks it as a part of one. */
  name: string;
  family: Family;
  bold: boolean;
  italic: boolean;
}

/** A letter as a font in the file draws it. */
export interface OwnGlyph {
  font: string;
  fontObject: PDFObject;
  bytes: Uint8Array;
  drawnBy: string;
  /** In ems. */
  advance: number;
}
/** What the file's fonts can draw, by the font's name: only letters seen on a page are sure to be in the file. */
export type OwnFaces = Map<string, Map<string, OwnGlyph>>;

export interface TextLine extends Style {
  /** Indexes in `Content.glyphs`. */
  glyphs: readonly number[];
  text: string;
  /** Where the line starts, on its baseline, in the frame. For text read from the right, where it ends. */
  x: number;
  y: number;
  /** Clockwise. */
  angle: number;
  size: number;
  /** How much wider than its font it is drawn. */
  stretch: number;
  width: number;
  /** What is added after each letter, and the whole space between two words, in ems. */
  tracking: number;
  wordGap: number | null;
  color: string;
  rtl: boolean;
  /** The words a scanner put behind its picture. */
  hidden: boolean;
  /** The next piece of the same line, when it follows close behind. */
  next: number | null;
}

const middle = (values: readonly number[]): number => [...values].sort((a, b) => a - b)[values.length >> 1] ?? 0;

/** What a font in the file looks like, from its name and the flags beside it. */
export function styleOf(context: PDFContext, font: PDFObject): Style {
  const value = font instanceof PDFRef ? context.lookup(font) : font;
  if (!(value instanceof PDFDict)) return { name: '', family: 'sans', bold: false, italic: false };
  const list = value.lookup(PDFName.of('DescendantFonts'));
  const inner = list && 'lookup' in list ? (list as { lookup: (i: number) => unknown }).lookup(0) : null;
  const descriptor = lookup(inner instanceof PDFDict ? inner : value, 'FontDescriptor', PDFDict);
  const name = (lookup(value, 'BaseFont', PDFName)?.decodeText() ?? '').replace(/^[A-Z]{6}\+/, '');
  const flags = lookup(descriptor, 'Flags', PDFNumber)?.asNumber() ?? 0;
  const weight = lookup(descriptor, 'FontWeight', PDFNumber)?.asNumber() ?? 0;
  const angle = lookup(descriptor, 'ItalicAngle', PDFNumber)?.asNumber() ?? 0;
  const mono = Boolean(flags & 1) || /mono|courier|consol|menlo|code|typewriter|cmtt/i.test(name);
  const sans = /sans|arial|helvet|calibri|verdana|tahoma|segoe|roboto|inter|gothic|futura|univers|lato|montreal|poppins|cmss/i.test(name);
  const serif = !sans && (Boolean(flags & 2) || /serif|times|roman|georgia|garamond|cambria|palatino|book|minion|caslon|tinos|^cm(r|b|ti|sl)|^sf(rm|bx|ti)|^lm(roman)?/i.test(name));
  return {
    name,
    family: mono ? 'mono' : serif ? 'serif' : 'sans',
    bold: weight >= 600 || Boolean(flags & (1 << 18)) || /bold|black|heavy|semib|demi|^cmb|^sfbx/i.test(name),
    italic: angle !== 0 || Boolean(flags & 64) || /ital|obliq|^cm(ti|sl)|^sfti/i.test(name),
  };
}

/** Characters no one can read or type: what is left when a font does not say what its letters are. */
const UNREADABLE = /[\p{Cc}\p{Co}\p{Cn}\ufffd]/gu;

interface Placed {
  index: number;
  g: Glyph;
  along: number;
  across: number;
  /** Where the letter ends. */
  end: number;
  size: number;
  /** Letters may share a line's piece when this is the same. */
  key: string;
}

/** Words with more room between them than this many ems are in different columns. */
const COLUMN_GAP = 0.9;
/** Letters with more room than this between them are in different words. */
const WORD_GAP = 0.17;

export function readLines(content: Content, context: PDFContext, frame: Frame): { lines: TextLine[]; faces: OwnFaces } {
  const styles = new Map<PDFObject, Style>();
  const faces: OwnFaces = new Map();
  const byAngle = new Map<number, Placed[]>();

  for (const [index, g] of content.glyphs.entries()) {
    const show = content.shows[g.show]!;
    const size = Math.hypot(g.up.x, g.up.y);
    const length = Math.hypot(g.along.x, g.along.y);
    if (!size || !length || show.vertical) continue;
    let style = styles.get(show.fontObject);
    if (!style) styles.set(show.fontObject, (style = styleOf(context, show.fontObject)));
    if (g.bytes && g.text) {
      const face = faces.get(style.name) ?? new Map<string, OwnGlyph>();
      faces.set(style.name, face);
      const own: OwnGlyph = { font: show.font, fontObject: show.fontObject, bytes: g.bytes, drawnBy: g.drawnBy, advance: g.advance };
      for (const text of new Set([g.text, g.text.normalize('NFKC')])) if (!face.has(text)) face.set(text, own);
    }
    const angle = Math.atan2(g.along.y, g.along.x);
    const turn = Math.round((angle * 180) / Math.PI);
    const [cos, sin] = [g.along.x / length, g.along.y / length];
    const along = g.origin.x * cos + g.origin.y * sin;
    const group = byAngle.get(turn) ?? [];
    byAngle.set(turn, group);
    group.push({
      index, g, along, across: g.origin.y * cos - g.origin.x * sin, end: along + g.advance * length, size,
      key: `${style.name}|${show.fill}|${show.hidden}|${size.toFixed(1)}`,
    });
  }

  const lines: TextLine[] = [];
  const finish = (piece: Placed[], follows: boolean): boolean => {
    while (piece.length && !piece.at(-1)!.g.text.trim()) piece.pop();
    if (!piece.length) return false;
    const first = piece[0]!;
    const { g } = first;
    const show = content.shows[g.show]!;
    const length = Math.hypot(g.along.x, g.along.y);
    let text = '';
    const between: number[] = [];
    const words: number[] = [];
    let last: Placed | null = null;
    let spaced = false;
    for (const p of piece) {
      if (!p.g.text.trim()) {
        spaced = true;
        continue;
      }
      if (last) {
        // The same letter again in nearly the same place is one letter, drawn twice to look bold.
        if (p.g.text === last.g.text && p.along - last.along < 0.12 * p.size) continue;
        const gap = (p.along - last.end) / length;
        if (spaced || gap > WORD_GAP) {
          text += ' ';
          words.push(gap);
        } else between.push(gap);
      }
      text += p.g.text;
      last = p;
      spaced = false;
    }
    if (!last) return false;
    text = text.normalize('NFKC');
    if ((text.match(UNREADABLE)?.length ?? 0) * 4 > text.length) return false;
    const rtl = isRtl(text);
    const start = toFrame(frame, g.origin);
    const angle = -Math.atan2(g.along.y, g.along.x);
    const width = last.end - first.along;
    const tracking = between.length ? middle(between) : 0;
    if (follows && lines.length) lines.at(-1)!.next = lines.length;
    lines.push({
      ...styles.get(show.fontObject)!,
      glyphs: piece.map((p) => p.index),
      text: rtl ? turnRtl(text) : text,
      x: rtl ? start.x + Math.cos(angle) * width : start.x,
      y: rtl ? start.y + Math.sin(angle) * width : start.y,
      angle: Math.abs(angle) < 0.0005 ? 0 : angle,
      size: first.size,
      stretch: length / first.size,
      width,
      tracking: Math.abs(tracking) < 0.012 ? 0 : tracking,
      wordGap: words.length ? middle(words) : null,
      color: show.fill ?? '#000000',
      rtl,
      hidden: show.hidden,
      next: null,
    });
    return true;
  };

  for (const group of byAngle.values()) {
    group.sort((a, b) => b.across - a.across || a.along - b.along);
    for (let from = 0; from < group.length; ) {
      // Letters whose baselines differ by less than this are on one line.
      const reach = group[from]!.across - 0.12 * group[from]!.size;
      let to = from;
      while (to < group.length && group[to]!.across >= reach) to++;
      const row = group.slice(from, to).sort((a, b) => a.along - b.along);
      from = to;
      let piece: Placed[] = [];
      let follows = false;
      let drawn = false;
      for (const p of row) {
        const before = piece.findLast((q) => q.g.advance > 0) ?? piece.at(-1);
        const far = before && p.along - before.end > COLUMN_GAP * Math.max(p.size, before.size);
        const blank = !p.g.text.trim();
        if (before && (far || (!blank && p.key !== piece.findLast((q) => q.g.text.trim())?.key))) {
          drawn = finish(piece, follows && drawn);
          follows = !far;
          piece = [];
        }
        // A piece never starts with a space.
        if (piece.length || !blank) piece.push(p);
      }
      finish(piece, follows && drawn);
    }
  }
  return { lines, faces };
}
