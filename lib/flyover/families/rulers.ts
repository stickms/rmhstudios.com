/**
 * The rulers (Sprint 16, 08, FR-1; REF-F25, E11): a ruler in document px down each edge of the reading column, ticks
 * every 50 px and a reading every `RULER_STEP` (500 px, counted from the surface's top), and at each band's start the
 * band's name in place of the reading. A ruler is made of short lying planes (`CHUNK` px each) rather than two long
 * ones, because a plane is rigid and the sheet bends: every chunk lies tangent to the curve at its own anchor, so the
 * numerals follow the bend.
 *
 * Ink and type come from the stylesheet (`rulers.css`: `--site-border` ticks, `t-meta` readings in `--site-text-muted`,
 * `t-label` band names in `--site-text`), so the ink follows the edition and a bought theme with nothing to re-read.
 * Space is asked of the margin lanes (P-7): the chunk that gets no slot draws nothing. On a phone the rulers are ticks
 * in the gutter with a reading every 1000 px, set along the ruler. Chunks are made when the window moves and kept;
 * settled, a frame only compares a few numbers.
 */
import { RULER_STEP, WINDOW_ABOVE, WINDOW_BELOW } from '../constants';
import type { Band, DocRect, DrawingFamily, DrawingPlane, FamilyContext, FrameContext, MarginSlot } from '../types';
import { createGuard, type MarkGuard } from './mark-guard';
import { anchorFor, fitText, firstStrongDirection, textWidth, type TextDir } from './mark-text';

/** One ruler plane's height, px: a plane is rigid, so it is short enough to follow the bend (a fifth of a viewport). */
export const CHUNK = RULER_STEP / 2;
/** A tick every this many px. */
export const TICK_STEP = 50;
/** A phone reads every this many px (Q8). */
export const PHONE_READING_STEP = 1000;
/** The ruler's width: desktop, phone (the gutter is 18 px). */
export const RULER_W = 56;
export const RULER_W_PHONE = 18;
const RULER_MIN_W = 28;
/** A desktop chunk that carries a band's name asks for room for the whole name, up to this, px. */
export const RULER_BAND_MAX_W = 160;
const RULER_MIN_W_PHONE = 12;
/** Margin priority: the rulers hug the strip, so everything else sits beyond them. */
const PRIORITY = 90;
const TICK_MINOR = 5;
const TICK_READING = 10;
const TICK_BAND = 14;
const TICK_PHONE_MINOR = 4;
const TICK_PHONE_READING = 8;
/**
 * A phone's label strip: its width (outside the gutter's ticks), the gap under a tick, the glyphs' height above their
 * baseline. 22 px: the strip reaches in over the row's padding and a rigid plane lands a few px inside the row's drawn
 * edge near the top of the viewport, so the glyphs stand 8 px further out than at 14 px (at 18 px a numeral at the top
 * of the viewport still met 3 px of a row's last glyph; the strip is the lane beyond the ticks, 22 px wide at 390).
 */
export const PHONE_LABEL_W = 22;
const PHONE_LABEL_GAP = 6;
const PHONE_LABEL_INSET = 3;
const PHONE_LABEL_ASCENT = 9;
/** A numeral stands this far from its lane's inner edge (px): the rigid chunk lands a few px inside the strip's drawn edge near the viewport's top and bottom, so the numerals keep clear of the row's text. */
const TEXT_INSET = 9;
const NUM_SIZE = 12;
const BAND_SIZE = 13;
/** A reading this close to a band's start gives way to the band's name, px. */
const YIELD = 18;
const YIELD_PHONE = 48;

export interface RulerText {
  /** Local to the chunk's top. */
  y: number;
  text: string;
  kind: 'num' | 'band';
}
export interface RulerTick {
  y: number;
  len: number;
}
export interface RulerMarks {
  ticks: RulerTick[];
  texts: RulerText[];
}
export interface RulerInput {
  /** The chunk's index: its top is `stripTop + index · CHUNK`. */
  index: number;
  stripTop: number;
  bands: readonly Band[];
  phone: boolean;
  /** `ctx.format.number`: the page's locale, its digits. */
  number(n: number): string;
  /** The label of the surface's start (value 0). */
  topLabel: string;
  /** The unit, shown once on the first reading after the top so the scale is named (desktop). */
  unit?: string;
}

/** The first and last chunk index the window needs: the planes' window, clamped to the column. */
export function chunkWindow(
  stripTop: number,
  stripBottom: number,
  scrollY: number,
  h: number,
): { first: number; last: number } | null {
  const from = Math.max(stripTop, scrollY - WINDOW_ABOVE * h);
  const to = Math.min(stripBottom, scrollY + WINDOW_BELOW * h);
  if (!(to > from)) return null;
  return { first: Math.floor((from - stripTop) / CHUNK), last: Math.floor((to - stripTop - 1e-6) / CHUNK) };
}

/** Where a chunk's ticks and texts are, in px from the chunk's top (pure: the families' drawing reads this). */
export function rulerMarks(input: RulerInput): RulerMarks {
  const { index, stripTop, bands, phone } = input;
  const top = stripTop + index * CHUNK;
  const bandMarks: RulerText[] = [];
  for (const b of bands) {
    if (b.label.trim() === '' || b.start < top || b.start >= top + CHUNK) continue;
    bandMarks.push({ y: b.start - top, text: b.label.trim(), kind: 'band' });
  }
  const yieldTo = phone ? YIELD_PHONE : YIELD;
  const readEvery = phone ? PHONE_READING_STEP : RULER_STEP;
  const ticks: RulerTick[] = [];
  const texts: RulerText[] = [];
  for (let k = 0; k * TICK_STEP < CHUNK; k += 1) {
    const value = index * CHUNK + k * TICK_STEP;
    const y = k * TICK_STEP;
    const reading = value % readEvery === 0;
    const taken = bandMarks.some((m) => Math.abs(m.y - y) < YIELD);
    if (!taken) {
      ticks.push({
        y,
        len: reading ? (phone ? TICK_PHONE_READING : TICK_READING) : phone ? TICK_PHONE_MINOR : TICK_MINOR,
      });
    }
    if (reading && !bandMarks.some((m) => Math.abs(m.y - y) < yieldTo)) {
      const named =
        !phone && value === RULER_STEP && input.unit ? `${input.number(value)} ${input.unit}` : input.number(value);
      texts.push({ y, text: value === 0 && input.topLabel !== '' ? input.topLabel : named, kind: 'num' });
    }
  }
  for (const m of bandMarks) ticks.push({ y: m.y, len: phone ? TICK_PHONE_READING : TICK_BAND });
  ticks.sort((a, b) => a.y - b.y);
  return { ticks, texts: [...texts, ...bandMarks].sort((a, b) => a.y - b.y) };
}

export interface RulerShape {
  /** One path: every tick as `M x y h ±len`. */
  path: string;
  texts: Array<{
    x: number;
    y: number;
    text: string;
    kind: 'num' | 'band';
    anchor: 'start' | 'end';
    dir: TextDir;
    rotate: boolean;
  }>;
}

/**
 * A chunk's marks as shapes in its own pixels. `side` is the lane's physical side of the strip: a left lane's ticks
 * grow out from its right edge, a right lane's from its left (the edge against the strip), so the drawing mirrors by
 * position and RTL needs nothing more. Numerals are always left to right; a band's name takes its own direction.
 *
 * A phone's ruler is the exception: its lane is the gutter plus the edge band, which reaches in over the row's padding
 * to within a few px of its text, so the slot it is granted hugs the text. Its ticks grow inward from the slot's outer
 * edge (`phoneTickEdge`, local px; the plane's own outer edge when not given), so they stand in the padding and the
 * gutter and never reach the text.
 */
export function rulerShape(
  marks: RulerMarks,
  side: 'left' | 'right',
  w: number,
  phone: boolean,
  withLabels = true,
  chunkH: number = CHUNK,
  phoneTickEdge?: number,
): RulerShape {
  const edge = phone ? (phoneTickEdge ?? (side === 'left' ? 0 : w)) : side === 'left' ? w : 0;
  const sign = (side === 'left') !== phone ? -1 : 1;
  const path = marks.ticks.map((t) => `M${edge} ${t.y}h${sign * t.len}`).join('');
  const texts: RulerShape['texts'] = [];
  for (const m of marks.texts) {
    const size = m.kind === 'band' ? BAND_SIZE : NUM_SIZE;
    const mono = m.kind === 'num';
    const dir: TextDir = m.kind === 'band' ? firstStrongDirection(m.text) : 'ltr';
    if (phone) {
      // Set along the ruler, reading downward from just under its tick, in the label strip outside the ticks (the
      // glyphs stand to the right of their baseline, so a left ruler's baseline is at its outer edge).
      if (!withLabels) continue;
      const text = fitText(m.text, chunkH - m.y - PHONE_LABEL_GAP - 2, size, mono);
      if (text === '') continue;
      const lineX = side === 'left' ? PHONE_LABEL_INSET : w - PHONE_LABEL_INSET - PHONE_LABEL_ASCENT;
      texts.push({
        x: lineX,
        y: m.y + PHONE_LABEL_GAP,
        text,
        kind: m.kind,
        anchor: dir === 'ltr' ? 'start' : 'end',
        dir,
        rotate: true,
      });
      continue;
    }
    const room = w - TEXT_INSET - 2;
    const text = m.kind === 'num' ? (textWidth(m.text, size, true) <= room ? m.text : '') : fitText(m.text, room, size);
    if (text === '') continue;
    const x = side === 'left' ? w - TEXT_INSET : TEXT_INSET;
    texts.push({
      x,
      y: Math.min(m.y + size + 1, chunkH - 1),
      text,
      kind: m.kind,
      anchor: anchorFor(side === 'left' ? 'right' : 'left', dir),
      dir,
      rotate: false,
    });
  }
  return { path, texts };
}

/** The width a chunk asks for: a phone's gutter, or the desktop ruler, widened for the name of a band it carries. */
export function rulerWidth(index: number, stripTop: number, bands: readonly Band[], phone: boolean): number {
  if (phone) return RULER_W_PHONE;
  const top = stripTop + index * CHUNK;
  let w = RULER_W;
  for (const b of bands) {
    const label = b.label.trim();
    if (label === '' || b.start < top || b.start >= top + CHUNK) continue;
    w = Math.max(w, Math.ceil(textWidth(label, BAND_SIZE)) + TEXT_INSET + 4);
  }
  return Math.min(w, RULER_BAND_MAX_W);
}

interface Chunk {
  index: number;
  /** The width last asked for (`rulerWidth`): asked again when a band arrives or changes. */
  w: number;
  slot: MarginSlot | null;
  plane: DrawingPlane | null;
  key: string;
  hidden: boolean;
  side: 'start' | 'end';
  /** A phone's strip for the labels, outside the ticks; asked for once the chunk has a label to carry. */
  labels: MarginSlot | null;
  labelsAsked: boolean;
}

const SVG_NS = 'http://www.w3.org/2000/svg';

function bandSignature(bands: readonly Band[], top: number): string {
  return bands
    .filter((b) => b.start >= top && b.start < top + CHUNK)
    .map((b) => `${Math.round(b.start)}:${b.label}`)
    .join('|');
}

let ctx: FamilyContext | null = null;
let guard: MarkGuard | null = null;
const chunks = new Map<string, Chunk>();

function keyOf(side: 'start' | 'end', index: number): string {
  return `${side}${index}`;
}

function reserve(c: FamilyContext, chunk: Chunk, top: number, phone: boolean, bands: readonly Band[]): void {
  chunk.w = rulerWidth(chunk.index, top - chunk.index * CHUNK, bands, phone);
  chunk.slot = c.margins.reserve({
    family: 'rulers',
    side: chunk.side,
    y: top,
    h: CHUNK,
    w: chunk.w,
    minW: phone ? RULER_MIN_W_PHONE : RULER_MIN_W,
    priority: PRIORITY,
  });
}

function dropChunk(chunk: Chunk, k = ''): void {
  if (k !== '') {
    guard?.forget(k);
    guard?.forget(`${k}:labels`);
  }
  chunk.labels?.release();
  chunk.labels = null;
  chunk.slot?.release();
  chunk.plane?.remove();
  chunk.slot = null;
  chunk.plane = null;
}

function draw(c: FamilyContext, f: FrameContext, chunk: Chunk, top: number, k: string): void {
  const slot = chunk.slot;
  const r = slot?.rect;
  const phone = f.vp.phone;
  const hide = (): void => {
    if (chunk.plane && !chunk.hidden) {
      (chunk.plane.el as HTMLElement).style.display = 'none';
      chunk.hidden = true;
    }
  };
  if (!slot || !r || r.w <= 0) return hide();
  const sig = bandSignature(f.bands, top);
  // A phone's labels get a strip of their own beside the ticks, so they stand in the gutter and not over the content.
  const carries = (chunk.index * CHUNK) % PHONE_READING_STEP === 0 || sig !== '';
  if (phone && carries && !chunk.labels && !chunk.labelsAsked) {
    chunk.labelsAsked = true;
    chunk.labels = c.margins.reserve({
      family: 'rulers',
      side: chunk.side,
      y: top,
      h: CHUNK,
      w: PHONE_LABEL_W,
      minW: PHONE_LABEL_W,
      priority: PRIORITY - 1,
    });
  }
  const ls = chunk.labels?.rect;
  let withLabels = phone && !!ls && ls.w > 0;
  const span = (labelled: boolean): DocRect => {
    const x0 = labelled ? Math.min(r.x, (ls as { x: number }).x) : r.x;
    const x1 = labelled ? Math.max(r.x + r.w, (ls as { x: number; w: number }).x + (ls as { w: number }).w) : r.x + r.w;
    return { x: x0, y: top, w: x1 - x0, h: CHUNK };
  };
  // A label strip that falls off the edge of the screen cannot be read: the ruler is then ticks only.
  if (withLabels && guard?.blocked(`${k}:labels`, f, span(true), true)) withLabels = false;
  const rect = span(withLabels);
  if (guard?.blocked(k, f, rect)) return hide();
  const side: 'left' | 'right' = r.x + r.w / 2 < (f.strip.left + f.strip.right) / 2 ? 'left' : 'right';
  const key = `${rect.x}|${rect.w}|${side}|${phone}|${withLabels}|${f.vp.rtl}|${sig}|${f.vp.w}`;
  if (chunk.plane && chunk.key === key && !chunk.hidden) return;
  if (!chunk.plane) {
    chunk.plane = c.plane({ layer: 'margin', kind: 'svg', rect });
    // Posed in this frame already: the engine writes the matrix only from the next one (no flat flash).
    (chunk.plane.el as HTMLElement).style.transform = f.geometry.planeMatrix(
      rect,
      { lift: 0, stand: 0, yaw: 0, raise: 0 },
      f.cam,
      f.vp,
    );
  } else chunk.plane.setRect(rect);
  const el = chunk.plane.el as SVGSVGElement;
  el.style.display = '';
  chunk.hidden = false;
  chunk.key = key;
  const marks = rulerMarks({
    index: chunk.index,
    stripTop: f.strip.top,
    bands: f.bands,
    phone,
    number: (n) => c.format.number(n),
    topLabel: c.labels['rulers-since-top'] ?? '',
    unit: c.labels['rulers-px-unit'] ?? '',
  });
  // The ruler slot's outer edge in the plane (the plane also spans the label strip when it carries labels).
  const tickEdge = side === 'left' ? r.x - rect.x : r.x + r.w - rect.x;
  const shape = rulerShape(marks, side, rect.w, phone, withLabels, CHUNK, tickEdge);
  const doc = el.ownerDocument;
  el.replaceChildren();
  el.setAttribute('class', 'fly-plane fly-rl');
  const path = doc.createElementNS(SVG_NS, 'path');
  path.setAttribute('class', 'fly-rl-tick');
  path.setAttribute('d', shape.path);
  el.appendChild(path);
  for (const t of shape.texts) {
    const node = doc.createElementNS(SVG_NS, 'text');
    node.setAttribute('class', t.kind === 'band' ? 'fly-rl-band' : 'fly-rl-num');
    node.setAttribute('x', String(t.x));
    node.setAttribute('y', String(t.y));
    node.setAttribute('direction', t.dir);
    node.setAttribute('text-anchor', t.anchor);
    if (t.rotate) node.setAttribute('transform', `rotate(90 ${t.x} ${t.y})`);
    node.textContent = t.text;
    el.appendChild(node);
  }
}

function sync(f: FrameContext): void {
  const c = ctx;
  if (!c) return;
  const win = chunkWindow(f.strip.top, f.strip.bottom, f.vp.scrollY, f.vp.h);
  const sides: Array<'start' | 'end'> = ['start', 'end'];
  for (const [k, chunk] of chunks) {
    if (!win || chunk.index < win.first || chunk.index > win.last) {
      dropChunk(chunk, k);
      chunks.delete(k);
    }
  }
  if (!win) return;
  for (let i = win.first; i <= win.last; i += 1) {
    const top = f.strip.top + i * CHUNK;
    for (const side of sides) {
      const k = keyOf(side, i);
      let chunk = chunks.get(k);
      if (!chunk) {
        chunk = {
          index: i,
          w: 0,
          slot: null,
          plane: null,
          key: '',
          hidden: false,
          side,
          labels: null,
          labelsAsked: false,
        };
        chunks.set(k, chunk);
        reserve(c, chunk, top, f.vp.phone, f.bands);
      }
      draw(c, f, chunk, top, k);
    }
  }
}

export const family: DrawingFamily = {
  id: 'rulers',
  minTier: 1,
  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
  },
  layout(f) {
    // A slot lost or never granted, or one too narrow for a band that arrived since, is asked for again whenever the
    // picture is re-measured.
    const c = ctx;
    if (!c) return;
    guard?.sample(f.vp.h);
    for (const chunk of chunks.values()) {
      chunk.labelsAsked = false;
      if (chunk.labels && chunk.labels.rect.w <= 0) {
        chunk.labels.release();
        chunk.labels = null;
      }
      const wanted = rulerWidth(chunk.index, f.strip.top, f.bands, f.vp.phone);
      if (!chunk.slot || chunk.slot.rect.w <= 0 || chunk.w !== wanted) {
        chunk.slot?.release();
        reserve(c, chunk, f.strip.top + chunk.index * CHUNK, f.vp.phone, f.bands);
      }
    }
  },
  frame(f) {
    sync(f);
    return false;
  },
  unmount() {
    for (const chunk of chunks.values()) dropChunk(chunk);
    chunks.clear();
    guard = null;
    ctx = null;
  },
};
