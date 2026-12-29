/** Draws what was added onto a page, as PDF operators. */
import { PDFDict, PDFObjectCopier, PDFRef, type PDFContext, type PDFObject } from '@cantoo/pdf-lib';
import { LEADING, type InkItem, type Item, type TextItem } from './edits';
import { isRtl, turnRtl } from './direction';
import { EmbeddedFont, HiddenFont } from './embed';
import { cornersOf, type Matrix, type Point, type Rect } from './geometry';
import { layLine } from './layout';
import { fromFrame, type Family, type Frame, type OwnFaces } from './lines';
import { hexString, nameToken, num } from './operators';
import type { Resources } from './resources';
import { strokePath } from './stroke';
import type { TrueType } from './ttf';

/** A line of text drawn by the browser, for a script its fonts must set. Its edges are in ems from the line's start. */
export interface DrawnText {
  png: Uint8Array;
  left: number;
  right: number;
  /** Above the line, and below it. */
  top: number;
  bottom: number;
}

export interface PictureFile {
  type: 'jpeg' | 'png';
  bytes: Uint8Array;
}

/** What drawing needs from the browser. */
export interface Tools {
  font: (family: Family, bold: boolean, italic: boolean) => Promise<TrueType>;
  measure: (text: string, item: TextItem) => number;
  draw: (text: string, item: TextItem) => Promise<DrawnText>;
  picture: (source: string) => PictureFile;
}

/** Words read from a scan, to be searched and copied where the picture shows them. */
export interface ReadWords {
  text: string;
  x: number;
  y: number;
  angle: number;
  size: number;
  width: number;
}

const FILES: Readonly<Record<Family, string>> = { sans: 'Arimo', serif: 'Tinos', mono: 'Cousine' };

const channel = (color: string, at: number) => parseInt(color.slice(at, at + 2), 16) / 255 || 0;
const colorOf = (color: string) => [1, 3, 5].map((at) => num(channel(color, at))).join(' ');

/** From the unit square a picture is drawn in, to a rectangle of the page. */
function placeOf(frame: Frame, rect: Rect, angle: number): Matrix {
  const [topLeft, , bottomRight, bottomLeft] = cornersOf(rect, angle).map((p) => fromFrame(frame, p)) as [Point, Point, Point, Point];
  return [bottomRight.x - bottomLeft.x, bottomRight.y - bottomLeft.y, topLeft.x - bottomLeft.x, topLeft.y - bottomLeft.y, bottomLeft.x, bottomLeft.y];
}
const matrixText = (m: Matrix) => m.map(num).join(' ');

export function fillRect(frame: Frame, rect: Rect, angle: number, color: string): string {
  const [a, ...rest] = cornersOf(rect, angle).map((p) => fromFrame(frame, p)) as [Point, ...Point[]];
  return `q ${colorOf(color)} rg ${num(a.x)} ${num(a.y)} m ${rest.map((p) => `${num(p.x)} ${num(p.y)} l`).join(' ')} h f Q`;
}

/** Writes onto the pages of one file, sharing fonts and pictures between them. */
export class PageWriter {
  private readonly fonts = new Map<string, Promise<EmbeddedFont>>();
  private readonly pictures = new Map<string, Promise<PDFRef>>();
  private readonly copied = new Map<PDFObject, PDFObject>();
  private readonly hidden: HiddenFont;
  private hiddenUsed = false;

  constructor(
    private readonly context: PDFContext,
    private readonly tools: Tools,
    /** Puts a picture's file in the PDF. */
    private readonly embedPicture: (file: PictureFile) => Promise<PDFRef>,
  ) {
    this.hidden = new HiddenFont(context);
  }

  private font(family: Family, bold: boolean, italic: boolean): Promise<EmbeddedFont> {
    const name = `${FILES[family]}${bold || italic ? '-' : ''}${bold ? 'Bold' : ''}${italic ? 'Italic' : ''}`;
    let font = this.fonts.get(name);
    if (!font) {
      const flags = 4 | (family === 'mono' ? 1 : 0) | (family === 'serif' ? 2 : 0) | (italic ? 64 : 0);
      this.fonts.set(name, (font = this.tools.font(family, bold, italic).then((f) => new EmbeddedFont(this.context, f, name, flags))));
    }
    return font;
  }

  /** A font of the file the page came from, brought along when that is another file. */
  private ownFont(font: PDFObject, from: PDFContext): PDFObject {
    if (from === this.context) return font;
    let copy = this.copied.get(font);
    if (!copy) {
      const value = font instanceof PDFRef ? from.lookup(font) : font;
      copy = value ? this.context.register(PDFObjectCopier.for(from, this.context).copy(value)) : font;
      this.copied.set(font, copy);
    }
    return copy;
  }

  private async text(item: TextItem, frame: Frame, resources: Resources, faces: OwnFaces, from: PDFContext): Promise<string> {
    const embedded = await this.font(item.family, item.bold, item.italic);
    const own = (item.own !== null && faces.get(item.own)) || null;
    const [cos, sin] = [Math.cos(item.angle), Math.sin(item.angle)];
    const out: string[] = [`q ${colorOf(item.color)} rg`];
    for (const [row, line] of item.text.split('\n').entries()) {
      const { pieces, width } = layLine(line, { font: embedded.font, own, measure: (t) => this.tools.measure(t, item) }, item);
      const em = item.size * item.stretch;
      const down = row * LEADING * item.size;
      const before = item.rtl ? -width * em : 0;
      const at = (x: number, y = 0): Point =>
        fromFrame(frame, { x: item.x + (before + x * em) * cos - (down + y * item.size) * sin, y: item.y + (before + x * em) * sin + (down + y * item.size) * cos });
      const show = (font: PDFObject, bytes: Uint8Array, x: number) => {
        const p = at(x);
        const matrix: Matrix = [cos * item.stretch, -sin * item.stretch, sin, cos, p.x, p.y];
        out.push(`BT ${nameToken(resources.add('Font', font))} ${num(item.size)} Tf ${num(item.tracking * item.size)} Tc ${matrixText(matrix)} Tm ${hexString(bytes)} Tj ET`);
      };
      for (const piece of pieces) {
        if (piece.by === 'font') show(embedded.ref, embedded.encode(piece.text), piece.x);
        else if (piece.by === 'own') {
          let { x } = piece;
          for (let i = 0; i < piece.letters.length; ) {
            const start = i;
            const startX = x;
            const { fontObject } = piece.letters[i]!;
            while (i < piece.letters.length && piece.letters[i]!.fontObject === fontObject) x += piece.letters[i++]!.advance + item.tracking;
            show(this.ownFont(fontObject, from), Uint8Array.from(piece.letters.slice(start, i).flatMap((l) => [...l.bytes])), startX);
          }
        } else {
          const drawn = await this.tools.draw(piece.text, item);
          const name = resources.add('XObject', await this.embedPicture({ type: 'png', bytes: drawn.png }));
          const [corner, right, top] = [at(drawn.left, drawn.bottom), at(drawn.right, drawn.bottom), at(drawn.left, -drawn.top)];
          out.push(`q ${matrixText([right.x - corner.x, right.y - corner.y, top.x - corner.x, top.y - corner.y, corner.x, corner.y])} cm ${nameToken(name)} Do Q`);
          const start = at(0);
          out.push(this.words({ text: piece.text, ...{ x: start.x - frame.left, y: frame.top - start.y }, angle: item.angle, size: item.size, width: width * em }, frame, resources));
        }
      }
    }
    return [...out, 'Q'].join('\n');
  }

  private async picture(source: string): Promise<PDFRef> {
    let ref = this.pictures.get(source);
    if (!ref) this.pictures.set(source, (ref = this.embedPicture(this.tools.picture(source))));
    return ref;
  }

  private ink(item: InkItem, frame: Frame, resources: Resources): string {
    const strokes = item.strokes.map((s) => {
      const points = s.map((p) => fromFrame(frame, p));
      const [a, b] = points;
      if (item.shape === 'box' && a && b) return `${num(a.x)} ${num(a.y)} ${num(b.x - a.x)} ${num(b.y - a.y)} re`;
      return strokePath(points, false);
    });
    const blend = item.shape === 'marker' ? `${nameToken(resources.add('ExtGState', this.context.obj({ Type: 'ExtGState', BM: 'Multiply' })))} gs ` : '';
    return `q ${blend}${colorOf(item.color)} RG ${num(item.width)} w ${item.shape === 'box' ? '0 J 0 j' : '1 J 1 j'}\n${strokes.join('\n')}\nS Q`;
  }

  /** Words nobody sees, over the picture of them. `x` and `y` are where they start from the left. */
  words(words: ReadWords, frame: Frame, resources: Resources): string {
    const text = isRtl(words.text) ? turnRtl(words.text) : words.text;
    const count = Array.from(text).length;
    if (!count || !(words.width > 0) || !(words.size > 0)) return '';
    this.hiddenUsed = true;
    const [cos, sin] = [Math.cos(words.angle), Math.sin(words.angle)];
    const stretch = words.width / (count * 0.5 * words.size);
    const p = fromFrame(frame, words);
    // Being hidden outlasts the words, so it is kept to them.
    return `q BT 3 Tr ${nameToken(resources.add('Font', this.hidden.ref))} ${num(words.size)} Tf ${matrixText([cos * stretch, -sin * stretch, sin, cos, p.x, p.y])} Tm ${hexString(this.hidden.encode(text))} Tj ET Q`;
  }

  /** The operators that draw `items`, which came from a page of the file `from`. */
  async items(items: readonly Item[], frame: Frame, resources: Resources, faces: OwnFaces, from: PDFContext): Promise<string> {
    const out: string[] = [];
    for (const item of items) {
      if (item.kind === 'text') out.push(await this.text(item, frame, resources, faces, from));
      else if (item.kind === 'ink') out.push(this.ink(item, frame, resources));
      else if (item.kind === 'picture') out.push(`q ${matrixText(placeOf(frame, item, item.angle))} cm ${nameToken(resources.add('XObject', await this.picture(item.source)))} Do Q`);
    }
    return out.join('\n');
  }

  async finish(): Promise<void> {
    for (const font of this.fonts.values()) (await font).finish();
    if (this.hiddenUsed) this.hidden.finish();
  }
}

/** Objects nothing in the file leads to any more: what was replaced, and pages taken out, would still be in it. */
export function dropUnused(context: PDFContext): void {
  const kept = new Set<PDFRef>();
  const queue: unknown[] = Object.values(context.trailerInfo);
  for (let next = queue.pop(); queue.length || next; next = queue.pop()) {
    if (next instanceof PDFRef) {
      if (kept.has(next)) continue;
      kept.add(next);
      queue.push(context.lookup(next));
    } else if (next instanceof PDFDict) queue.push(...next.values());
    else if (next && typeof next === 'object') {
      if ('dict' in next) queue.push(next.dict);
      if ('asArray' in next) queue.push(...(next as { asArray: () => unknown[] }).asArray());
    }
  }
  for (const [ref] of context.enumerateIndirectObjects()) if (!kept.has(ref)) context.delete(ref);
}
