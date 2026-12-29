/**
 * Takes things off a page for good: letters out of the strings that show them, shapes out of the drawing, and the part
 * of a picture under an area out of its pixels. Everything else keeps the bytes it had, so the page looks as it did.
 */
import { PDFDict, PDFName, type PDFContext, type PDFPageLeaf, type PDFRawStream, type PDFRef } from '@cantoo/pdf-lib';
import type { Content, PictureUse, Scope, Show } from './content';
import { apply, inside, invert, overlap, type Point } from './geometry';
import { hexString, nameToken, num, type Operand } from './operators';
import { Resources } from './resources';

export interface Area {
  /** On the page, y up, in order around it. */
  corners: readonly Point[];
}

export interface Removal {
  /** Indexes in `Content.glyphs`. */
  glyphs: ReadonlySet<number>;
  areas: readonly Area[];
}

/** A picture to take areas out of. */
export interface PictureTask {
  use: PictureUse;
  /** Each area by its index in the removal, its corners as shares of the picture, from its top left. */
  areas: readonly { index: number; corners: readonly Point[] }[];
}
/** Draws a picture again without some areas, and gives the new one's place in the file, or null if it cannot be read. */
export type CleanPicture = (task: PictureTask) => Promise<PDFRef | null>;

export interface Removed {
  /** Areas something still shows in, by index: a line that runs through, or a picture that could not be read. */
  left: ReadonlyMap<number, 'line' | 'picture'>;
  /** What the page names, now its own. */
  resources: Resources;
  /** The page's operators, without what was removed. */
  bytes: Uint8Array;
}

const encoder = new TextEncoder();

/** The part of a letter that says it is there: from its line to the height of an x, a little inside its width. */
function bodyOf(content: Content, index: number): Point[] {
  const g = content.glyphs[index]!;
  const at = (x: number, y: number): Point => ({ x: g.origin.x + g.along.x * x + g.up.x * y, y: g.origin.y + g.along.y * x + g.up.y * y });
  if (content.shows[g.show]!.vertical) return [at(-0.4, 0), at(0.4, 0), at(0.4, g.advance * 0.85), at(-0.4, g.advance * 0.85)];
  const [from, to] = [g.advance * 0.15, g.advance * 0.85];
  return [at(from, 0.02), at(to, 0.02), at(to, 0.5), at(from, 0.5)];
}

/** Letters under any of the areas. */
export function glyphsUnder(content: Content, areas: readonly Area[]): Set<number> {
  const found = new Set<number>();
  content.glyphs.forEach((g, i) => {
    if (g.advance !== 0 && areas.some((a) => overlap(bodyOf(content, i), a.corners))) found.add(i);
  });
  return found;
}

/** `show` without some of its letters. The pen moves as far as it did, so what follows on the line stays put. */
function withoutGlyphs(content: Content, show: Show, gone: ReadonlySet<number>): string {
  const { name, operands } = show.scope.operators[show.at]!;
  const parts: string[] = [];
  let bytes: number[] = [];
  let move = 0;
  const flushText = () => {
    if (bytes.length) parts.push(hexString(Uint8Array.from(bytes)));
    bytes = [];
  };
  const flushMove = () => {
    if (Math.abs(move) > 0.001) parts.push(num(move));
    move = 0;
  };
  // Where one letter's bytes cannot be told from the next one's, the whole string goes.
  const whole = show.items.some((i) => typeof i !== 'number' && !content.glyphs[i.glyph]!.bytes);
  for (const item of show.items) {
    if (typeof item === 'number') {
      flushText();
      move += item;
      continue;
    }
    const g = content.glyphs[item.glyph]!;
    if (whole || gone.has(item.glyph)) {
      flushText();
      move -= 1000 * (g.advance + show.charSpace + (g.space ? show.wordSpace : 0));
    } else {
      flushMove();
      bytes.push(...g.bytes!);
    }
  }
  flushText();
  flushMove();
  const before = name === "'" ? 'T* ' : name === '"' ? `${operands.slice(0, 2).map((o) => num(o.kind === 'number' ? o.value : 0)).join(' Tw ')} Tc T* ` : '';
  return `${before}[${parts.join(' ')}] TJ`;
}

/** The marks around text, without the copy of it they carry for screen readers and copying. */
function withoutOwnText(scope: Scope, at: number): string {
  const { operands } = scope.operators[at]!;
  const [tag, properties] = operands;
  const id: Operand | undefined = properties?.kind === 'dict' ? properties.entries.get('MCID') : undefined;
  const label = tag?.kind === 'name' ? nameToken(tag.value) : '/Span';
  return id?.kind === 'number' ? `${label} <</MCID ${num(id.value)}>> BDC` : `${label} BMC`;
}

function crosses(lines: readonly (readonly Point[])[], corners: readonly Point[]): boolean {
  return lines.some((line) => line.some((p, i) => (i > 0 ? overlap([line[i - 1]!, p], corners) : inside(p, corners))));
}

/** Joins what is left of `scope.bytes` with what replaces some of its operators. */
function rewritten(scope: Scope, changes: ReadonlyMap<number, string>): Uint8Array {
  const parts: Uint8Array[] = [];
  let from = 0;
  for (const [at, text] of [...changes].sort((a, b) => a[0] - b[0])) {
    const { start, end } = scope.operators[at]!;
    parts.push(scope.bytes.subarray(from, start), encoder.encode(text));
    from = end;
  }
  parts.push(scope.bytes.subarray(from));
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

export async function removeFrom(context: PDFContext, page: PDFPageLeaf, content: Content, removal: Removal, clean: CleanPicture): Promise<Removed> {
  const gone = new Set([...removal.glyphs, ...glyphsUnder(content, removal.areas)]);
  const left = new Map<number, 'line' | 'picture'>();
  const changes = new Map<Scope, Map<number, string>>();
  const change = (scope: Scope, at: number, text: string) => {
    const own = changes.get(scope) ?? new Map<number, string>();
    changes.set(scope, own.set(at, text));
  };
  const lists = new Map<Scope, Resources>();
  const listOf = (scope: Scope): Resources => {
    const list = lists.get(scope) ?? new Resources(context, scope.resources);
    lists.set(scope, list);
    return list;
  };

  for (const index of new Set([...gone].map((g) => content.glyphs[g]!.show))) {
    const show = content.shows[index]!;
    change(show.scope, show.at, withoutGlyphs(content, show, gone));
    for (const mark of content.marked.get(index) ?? []) change(mark.scope, mark.at, withoutOwnText(mark.scope, mark.at));
  }

  for (const shape of content.shapes) {
    const points = shape.lines.flat();
    if (!shape.clips && removal.areas.some((a) => points.every((p) => inside(p, a.corners)))) {
      for (let at = shape.from; at <= shape.to; at++) change(shape.scope, at, '');
      continue;
    }
    removal.areas.forEach((a, i) => {
      if (!left.has(i) && crosses(shape.lines, a.corners)) left.set(i, 'line');
    });
  }

  for (const use of content.pictures) {
    const corners = ([[0, 0], [1, 0], [1, 1], [0, 1]] as const).map(([x, y]) => apply(use.matrix, { x, y }));
    const over = removal.areas.map((a, index) => ({ ...a, index })).filter((a) => overlap(a.corners, corners));
    if (!over.length) continue;
    if (over.some((a) => corners.every((c) => inside(c, a.corners)))) {
      change(use.scope, use.at, '');
      continue;
    }
    const back = invert(use.matrix);
    const areas = over.map((a) => ({
      index: a.index,
      corners: a.corners.map((p) => {
        const q = back ? apply(back, p) : p;
        return { x: q.x, y: 1 - q.y };
      }),
    }));
    const cleaned = back && use.mark !== null ? await clean({ use, areas }) : null;
    if (cleaned) change(use.scope, use.at, `${nameToken(listOf(use.scope).add('XObject', cleaned))} Do`);
    else for (const a of over) left.set(a.index, 'picture');
  }

  const settle = (scope: Scope): boolean => {
    for (const [at, form] of scope.forms) {
      if (!settle(form.scope)) continue;
      const dict = form.stream.dict.clone(context);
      for (const key of ['Filter', 'DecodeParms', 'Length', 'DL', 'PieceInfo']) dict.delete(PDFName.of(key));
      dict.set(PDFName.of('Resources'), listOf(form.scope).dict);
      const stream: PDFRawStream = context.flateStream(rewritten(form.scope, changes.get(form.scope) ?? new Map()));
      for (const [key, value] of dict.entries()) if (!stream.dict.has(key)) stream.dict.set(key, value);
      change(scope, at, `${nameToken(listOf(scope).add('XObject', context.register(stream)))} Do`);
    }
    return changes.has(scope);
  };
  settle(content.page);
  if (gone.size || removal.areas.length) forgetCopies(page);
  return { left, resources: listOf(content.page), bytes: rewritten(content.page, changes.get(content.page) ?? new Map()) };
}

/** Other pictures of the page the file may hold, from before the change: its thumbnail, and a drawing program's own copy. */
function forgetCopies(page: PDFPageLeaf): void {
  for (const key of ['Thumb', 'PieceInfo']) page.delete(PDFName.of(key));
}

/** What the document says a page's parts read as, for screen readers, which would keep words that were taken off it. */
export function forgetReadings(context: PDFContext, catalog: PDFDict, pages: ReadonlySet<PDFRef>): void {
  const root = catalog.lookup(PDFName.of('StructTreeRoot'));
  if (!(root instanceof PDFDict) || pages.size === 0) return;
  // An element without a page of its own is on its parent's.
  const seen = new Set<unknown>();
  const queue: { value: unknown; on: boolean }[] = [{ value: root, on: false }];
  for (let next = queue.pop(); next; next = queue.pop()) {
    const { value } = next;
    if (seen.has(value)) continue;
    seen.add(value);
    if (value instanceof PDFDict) {
      const page = value.get(PDFName.of('Pg'));
      const on = page ? pages.has(page as PDFRef) : next.on;
      if (on) for (const key of ['ActualText', 'Alt', 'E']) value.delete(PDFName.of(key));
      queue.push({ value: value.lookup(PDFName.of('K')), on });
    } else if (value && typeof value === 'object' && 'asArray' in value) {
      const list = (value as { asArray: () => unknown[] }).asArray();
      for (const item of list) queue.push({ value: context.lookup(item as PDFRef) ?? item, on: next.on });
    }
  }
}
