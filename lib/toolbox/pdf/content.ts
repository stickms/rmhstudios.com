/**
 * Follows a page's operators as a reader would, to learn where every letter, picture and shape on it is and which bytes
 * draw it. Forms (a drawing the page uses by name, with its own operators) are followed too.
 */
import { PDFArray, PDFDict, PDFName, PDFNumber, PDFRawStream, PDFRef, PDFStream, decodePDFRawStream, type PDFContext, type PDFObject, type PDFPageLeaf } from '@cantoo/pdf-lib';
import { apply, IDENTITY, multiply, type Matrix, type Point } from './geometry';
import type { GlyphMark, PageMarks } from './marks';
import { readOperators, type Operand, type Operator } from './operators';

/** One list of operators: the page's own, or a form's. */
export interface Scope {
  bytes: Uint8Array;
  operators: readonly Operator[];
  resources: PDFDict | undefined;
  /** The forms this one draws, by the index of the operator that does. */
  forms: Map<number, { scope: Scope; stream: PDFRawStream }>;
  /** `q` without its `Q` at the end, and `Q` without its `q`. */
  unclosed: number;
  unopened: number;
}

export interface Show {
  scope: Scope;
  /** The operator's index in its scope. */
  at: number;
  /** pdf.js's name for its font. */
  font: string;
  /** The font in the file: a reference to it where there is one. */
  fontObject: PDFObject;
  /** `Tfs`, as set. */
  size: number;
  /** Character and word spacing over the size, in ems. */
  charSpace: number;
  wordSpace: number;
  vertical: boolean;
  /** Drawn in no colour at all: the text a scanner puts behind its picture. */
  hidden: boolean;
  fill: string | null;
  /** Letters by their index in `Content.glyphs`, and the numbers between them. */
  items: readonly (number | { glyph: number })[];
}

export interface Glyph extends GlyphMark {
  /** Index in `Content.shows`. */
  show: number;
  /** What it is in the string that shows it, or null where its bytes cannot be told from its neighbours'. */
  bytes: Uint8Array | null;
  /** Where the pen is, in points from the page's own origin, y up. */
  origin: Point;
  /** One em along the line, and one up from it. */
  along: Point;
  up: Point;
}

export interface PictureUse {
  scope: Scope;
  at: number;
  /** Index in `PageMarks.pictures`, or null when pdf.js could not read it. */
  mark: number | null;
  dict: PDFDict | null;
  /** From the unit square it is drawn in, to the page. */
  matrix: Matrix;
}

/** A shape that is painted: the operators from its first point to the one that paints it. */
export interface ShapeUse {
  scope: Scope;
  from: number;
  to: number;
  /** Its lines, curves by their control points. */
  lines: readonly (readonly Point[])[];
  /** It is also what later drawing is cut to, so its points must stay. */
  clips: boolean;
}

export interface MarkedText {
  scope: Scope;
  /** The operator that gives the text inside other words to be read out or copied (`ActualText`). */
  at: number;
}

export interface Content {
  page: Scope;
  shows: readonly Show[];
  glyphs: readonly Glyph[];
  pictures: readonly PictureUse[];
  shapes: readonly ShapeUse[];
  /** For each show, the marks it is inside that carry their own text. */
  marked: ReadonlyMap<number, readonly MarkedText[]>;
  /** Whether every text pdf.js saw was found in the page's operators. If not, no letter's place is sure. */
  matched: boolean;
}

/** Forms in forms deeper than this are damage, or a trap. */
const DEEPEST = 16;

const name = (key: string) => PDFName.of(key);
export function lookup<T extends PDFObject>(dict: PDFDict | undefined, key: string, type: { readonly prototype: T }): T | undefined {
  const value = dict?.lookup(name(key));
  return value instanceof (type as unknown as abstract new () => T) ? value : undefined;
}
const numbers = (array: PDFArray | undefined): number[] => (array ? array.asArray().map((v) => (v instanceof PDFNumber ? v.asNumber() : 0)) : []);
const matrixOf = (values: readonly number[]): Matrix => (values.length >= 6 ? (values.slice(0, 6) as unknown as Matrix) : IDENTITY);

const decoded = (stream: PDFStream): Uint8Array => (stream instanceof PDFRawStream ? decodePDFRawStream(stream).decode() : stream.getContents());

/** The page's operators, its several streams joined as the format says to: a word never runs from one to the next. */
export function contentBytes(page: PDFPageLeaf): Uint8Array {
  const contents = page.Contents();
  const streams = contents instanceof PDFArray ? contents.asArray().map((_, i) => contents.lookup(i)) : [contents];
  const parts = streams.filter((s): s is PDFStream => s instanceof PDFStream).map(decoded);
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length + 1, 0)).fill(10);
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length + 1;
  }
  return out;
}

interface State {
  ctm: Matrix;
  font: PDFObject | null;
  size: number;
  charSpace: number;
  wordSpace: number;
  stretch: number;
  leading: number;
  rise: number;
  mode: number;
}

const START: State = { ctm: IDENTITY, font: null, size: 0, charSpace: 0, wordSpace: 0, stretch: 1, leading: 0, rise: 0, mode: 0 };

export function readContent(page: PDFPageLeaf, context: PDFContext, marks: PageMarks): Content {
  const shows: Show[] = [];
  const glyphs: Glyph[] = [];
  const pictures: PictureUse[] = [];
  const shapes: ShapeUse[] = [];
  const marked = new Map<number, MarkedText[]>();
  let nextText = 0;
  let nextPicture = 0;
  let matched = true;

  const run = (bytes: Uint8Array, resources: PDFDict | undefined, inherited: State, depth: number, within: readonly MarkedText[]): Scope => {
    const operators = readOperators(bytes);
    const scope: Scope = { bytes, operators, resources, forms: new Map(), unclosed: 0, unopened: 0 };
    let state = inherited;
    const stack: State[] = [];
    let line: Matrix = IDENTITY;
    let text: Matrix = IDENTITY;
    let path: Point[][] = [];
    let pathFrom = -1;
    let clips = false;
    let open: (MarkedText | null)[] = [];

    const point = (x: number, y: number) => {
      if (path.length === 0) path.push([]);
      path.at(-1)!.push(apply(state.ctm, { x, y }));
    };
    const moveLine = (x: number, y: number) => {
      line = multiply([1, 0, 0, 1, x, y], line);
      text = line;
    };

    const show = (at: number, strings: readonly Uint8Array[]) => {
      if (!state.font) return;
      const mark = marks.texts[nextText++];
      if (!mark) {
        matched = false;
        return;
      }
      const vertical = marks.fonts[mark.font]?.vertical ?? false;
      const letters = mark.items.filter((i): i is GlyphMark => typeof i !== 'number');
      const length = strings.reduce((n, s) => n + s.length, 0);
      if (length < letters.length) matched = false;
      // One byte each, or two. Where a font mixes the two, the show is changed as a whole or not at all.
      const each = letters.length && length % letters.length === 0 && length / letters.length <= 2 ? length / letters.length : 0;
      const all = new Uint8Array(length);
      let filled = 0;
      for (const s of strings) {
        all.set(s, filled);
        filled += s.length;
      }
      const { size, stretch, rise } = state;
      const em = size || 1;
      const index = shows.length;
      const items: Show['items'][number][] = [];
      let letter = 0;
      for (const item of mark.items) {
        const amount = typeof item === 'number' ? (-item / 1000) * size : item.advance * size + state.charSpace + (item.space ? state.wordSpace : 0);
        if (typeof item === 'number') items.push(item);
        else {
          const m = multiply(multiply([size * stretch, 0, 0, size, 0, rise], text), state.ctm);
          items.push({ glyph: glyphs.length });
          glyphs.push({
            ...item,
            show: index,
            bytes: each ? all.subarray(letter * each, (letter + 1) * each) : null,
            origin: { x: m[4], y: m[5] },
            along: { x: m[0], y: m[1] },
            up: { x: m[2], y: m[3] },
          });
          letter++;
        }
        text = multiply(vertical ? [1, 0, 0, 1, 0, amount] : [1, 0, 0, 1, amount * stretch, 0], text);
      }
      shows.push({
        scope, at, font: mark.font, fontObject: state.font, size, vertical, items,
        charSpace: state.charSpace / em, wordSpace: state.wordSpace / em, hidden: state.mode === 3 || state.mode === 7, fill: mark.fill,
      });
      const inside = [...within, ...open.filter((m) => m !== null)];
      if (inside.length) marked.set(index, inside);
    };

    for (const [at, { name: op, operands }] of operators.entries()) {
      const n = operands.map((o) => (o.kind === 'number' ? o.value : 0));
      const first = operands[0];
      if (path.length === 0 && (op === 'm' || op === 're')) pathFrom = at;
      switch (op) {
        case 'q':
          stack.push(state);
          break;
        case 'Q': {
          const back = stack.pop();
          if (back) state = back;
          else scope.unopened++;
          break;
        }
        case 'cm':
          state = { ...state, ctm: multiply(matrixOf(n), state.ctm) };
          break;
        case 'gs': {
          const set = lookup(lookup(resources, 'ExtGState', PDFDict), first?.kind === 'name' ? first.value : '', PDFDict);
          const font = lookup(set, 'Font', PDFArray);
          if (font) state = { ...state, font: font.get(0), size: numbers(font)[1] ?? 0 };
          break;
        }
        case 'BT':
          line = IDENTITY;
          text = IDENTITY;
          break;
        case 'Tc':
          state = { ...state, charSpace: n[0] ?? 0 };
          break;
        case 'Tw':
          state = { ...state, wordSpace: n[0] ?? 0 };
          break;
        case 'Tz':
          state = { ...state, stretch: (n[0] ?? 100) / 100 };
          break;
        case 'TL':
          state = { ...state, leading: n[0] ?? 0 };
          break;
        case 'Ts':
          state = { ...state, rise: n[0] ?? 0 };
          break;
        case 'Tr':
          state = { ...state, mode: n[0] ?? 0 };
          break;
        case 'Tf': {
          const key = first?.kind === 'name' ? first.value : '';
          // A font the page does not have is still text: pdf.js draws it with one of its own.
          state = { ...state, font: lookup(resources, 'Font', PDFDict)?.get(name(key)) ?? name(key), size: n[1] ?? 0 };
          break;
        }
        case 'Td':
          moveLine(n[0] ?? 0, n[1] ?? 0);
          break;
        case 'TD':
          state = { ...state, leading: -(n[1] ?? 0) };
          moveLine(n[0] ?? 0, n[1] ?? 0);
          break;
        case 'Tm':
          line = matrixOf(n);
          text = line;
          break;
        case 'T*':
          moveLine(0, -state.leading);
          break;
        case 'Tj':
          if (first?.kind === 'string') show(at, [first.bytes]);
          break;
        case 'TJ':
          if (first?.kind === 'array') show(at, first.items.filter((i): i is Extract<Operand, { kind: 'string' }> => i.kind === 'string').map((i) => i.bytes));
          break;
        case "'":
          moveLine(0, -state.leading);
          if (first?.kind === 'string') show(at, [first.bytes]);
          break;
        case '"': {
          const words = operands[2];
          state = { ...state, wordSpace: n[0] ?? 0, charSpace: n[1] ?? 0 };
          moveLine(0, -state.leading);
          if (words?.kind === 'string') show(at, [words.bytes]);
          break;
        }
        case 'BDC':
        case 'BMC': {
          const properties = operands[1];
          const own = properties?.kind === 'dict' ? properties.entries.has('ActualText') : properties?.kind === 'name' && Boolean(lookup(lookup(resources, 'Properties', PDFDict), properties.value, PDFDict)?.has(name('ActualText')));
          open.push(own ? { scope, at } : null);
          break;
        }
        case 'EMC':
          open = open.slice(0, -1);
          break;
        case 'm':
          path.push([]);
          point(n[0] ?? 0, n[1] ?? 0);
          break;
        case 'h': {
          const start = path.at(-1)?.[0];
          if (start) path.at(-1)!.push(start);
          break;
        }
        case 'l':
          point(n[0] ?? 0, n[1] ?? 0);
          break;
        case 'c':
          point(n[0] ?? 0, n[1] ?? 0);
          point(n[2] ?? 0, n[3] ?? 0);
          point(n[4] ?? 0, n[5] ?? 0);
          break;
        case 'v':
        case 'y':
          point(n[0] ?? 0, n[1] ?? 0);
          point(n[2] ?? 0, n[3] ?? 0);
          break;
        case 're': {
          const [x = 0, y = 0, w = 0, h = 0] = n;
          path.push([]);
          for (const [i, j] of [[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]] as const) point(x + i * w, y + j * h);
          break;
        }
        case 'W':
        case 'W*':
          clips = true;
          break;
        case 'f':
        case 'F':
        case 'f*':
        case 'B':
        case 'B*':
        case 'b':
        case 'b*':
        case 'S':
        case 's':
        case 'n':
          if (op !== 'n' && path.length) shapes.push({ scope, from: pathFrom, to: at, lines: path, clips });
          path = [];
          clips = false;
          break;
        case 'BI':
          pictures.push({ scope, at, mark: nextPicture < marks.pictures.length ? nextPicture : null, dict: null, matrix: state.ctm });
          nextPicture++;
          break;
        case 'Do': {
          const key = first?.kind === 'name' ? first.value : '';
          const target = lookup(lookup(resources, 'XObject', PDFDict), key, PDFStream);
          const kind = lookup(target?.dict, 'Subtype', PDFName)?.decodeText();
          if (kind === 'Image') {
            pictures.push({ scope, at, mark: nextPicture < marks.pictures.length ? nextPicture : null, dict: target!.dict, matrix: state.ctm });
            nextPicture++;
          } else if (kind === 'Form' && target instanceof PDFRawStream && depth < DEEPEST) {
            const own = matrixOf(numbers(lookup(target.dict, 'Matrix', PDFArray)));
            const inner = run(decoded(target), lookup(target.dict, 'Resources', PDFDict) ?? resources, { ...state, ctm: multiply(own, state.ctm) }, depth + 1, [...within, ...open.filter((m) => m !== null)]);
            scope.forms.set(at, { scope: inner, stream: target });
          }
          break;
        }
        default:
      }
    }
    scope.unclosed = stack.length;
    return scope;
  };

  const scope = run(contentBytes(page), page.Resources(), START, 0, []);
  if (nextText !== marks.texts.length) matched = false;
  // Pictures pdf.js could not read are missing from its list, so none can be told from the next.
  if (nextPicture !== marks.pictures.length) for (const picture of pictures) picture.mark = null;
  return { page: scope, shows, glyphs, pictures, shapes, marked, matched };
}

/** The object a reference stands for. */
export const resolve = (context: PDFContext, value: PDFObject): PDFObject | undefined => (value instanceof PDFRef ? context.lookup(value) : value);
