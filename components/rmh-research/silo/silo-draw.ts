/**
 * Everything the silo draws on a 2D canvas before three.js sees it: the poured concrete (colour and relief), the
 * weathering, the light's glow and haze, the sheets on the wall, the blank search sheet, and the name and the
 * words painted on the wall. All of it is drawn here by the studio's own code. No picture file, no texture pack.
 *
 * No three.js in this file: it hands back canvases, and silo-scene.ts wraps them as textures.
 *
 * Type: every sheet is set in the two family lists the page passes: the book face (the microsite's Literata stack) at
 * three weights, 400 for running text, 520 for titles and 620 for labels, and the typed hand (IBM Plex Mono) at 400
 * and 600 for the kind and the meta line, as the paper's placard sets them.
 */
import type { SiloRecord, SiloSearch } from './silo-types';
import { mulberry32 } from '@/lib/core/rng';
import { NAME_FILL, SHEET_PX_H, SHEET_PX_W, mod } from './silo-math';

export type Ctx = CanvasRenderingContext2D;

/** What a sheet is drawn with: the page's palette and the reading direction. */
export type SheetStyle = {
  paper: string;
  ink: string;
  muted: string;
  rule: string;
  /** The book face: titles, notes and the painted words. */
  font: string;
  /** The typed hand: the kind and the meta line. */
  mono: string;
  rtl: boolean;
};

export const W_TEXT = 400;
export const W_TITLE = 520;
export const W_LABEL = 620;
/** The typed hand has two weights: running data and the kind. */
export const M_TEXT = 400;
export const M_LABEL = 600;

/** The faces to ask the browser for before the sheets are drawn again: three of the book face and two of the typed hand. */
export const fontSpecs = (family: string, mono?: string): string[] => [
  ...[W_TEXT, W_TITLE, W_LABEL].map((w) => `${w} 40px ${family}`),
  ...(mono ? [M_TEXT, M_LABEL].map((w) => `${w} 40px ${mono}`) : []),
];

/** `readBack` is for a canvas whose pixels are read again after drawing: the browser keeps it in main memory. */
export function makeCanvas(w: number, h: number, readBack = false): { canvas: HTMLCanvasElement; ctx: Ctx } {
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(w));
  canvas.height = Math.max(1, Math.round(h));
  const ctx = canvas.getContext('2d', readBack ? { willReadFrequently: true } : undefined);
  if (!ctx) throw new Error('silo: no 2D canvas');
  return { canvas, ctx };
}

/** A CSS colour as red, green and blue from 0 to 255, read back from a canvas so any CSS syntax works. */
export function cssColour(color: string): [number, number, number] {
  const { ctx } = makeCanvas(1, 1, true);
  ctx.fillStyle = '#808080';
  ctx.fillStyle = color;
  ctx.fillRect(0, 0, 1, 1);
  const d = ctx.getImageData(0, 0, 1, 1).data;
  return [d[0] ?? 0, d[1] ?? 0, d[2] ?? 0];
}

/** The relative luminance (0 to 1) of a CSS colour. */
export function cssLuminance(color: string): number {
  const lin = (v: number) => {
    const c = v / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  const [r, g, b] = cssColour(color);
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

const chars = (s: string): string[] => Array.from(s);

/** Cut `text` to fit `width`, ending in an ellipsis when anything was cut. */
export function clipText(g: Ctx, text: string, width: number): string {
  if (g.measureText(text).width <= width) return text;
  const cs = chars(text.replace(/…$/, ''));
  while (cs.length > 1 && g.measureText(cs.join('').trimEnd() + '…').width > width) cs.pop();
  return cs.join('').trimEnd() + '…';
}

/**
 * Break `text` into lines no wider than `width`. A word longer than a line is broken inside. Past `max` lines the
 * last one ends in an ellipsis. A line break in the text starts a new line.
 */
export function wrapLines(g: Ctx, text: string, width: number, max = Infinity): string[] {
  const out: string[] = [];
  const full = (): boolean => out.length > max;
  for (const para of String(text).split(/\n+/)) {
    let line = '';
    for (const word of para.split(/\s+/).filter(Boolean)) {
      if (full()) break;
      const trial = line ? `${line} ${word}` : word;
      if (g.measureText(trial).width <= width) {
        line = trial;
        continue;
      }
      if (line) out.push(line);
      // A word longer than a line is broken inside. Each piece is found by bisection over a bounded stretch, so a long
      // unbroken string costs a few measures a line and not one for every letter (the lines past `max` are not made).
      const cs = chars(word);
      let at = 0;
      while (cs.length - at > 1 && !full()) {
        const rest = cs.slice(at, at + 400);
        if (cs.length - at <= 400 && g.measureText(rest.join('')).width <= width) break;
        let lo = 1;
        let hi = rest.length - 1;
        while (lo < hi) {
          const mid = (lo + hi + 1) >> 1;
          if (g.measureText(rest.slice(0, mid).join('')).width <= width) lo = mid;
          else hi = mid - 1;
        }
        out.push(rest.slice(0, lo).join(''));
        at += lo;
      }
      line = cs.slice(at).join('');
    }
    if (line) out.push(line);
    if (full()) break;
  }
  if (out.length > max) {
    const kept = out.slice(0, Math.max(1, max));
    const last = kept.length - 1;
    kept[last] = clipText(g, `${kept[last] ?? ''}…`, width);
    return kept;
  }
  return out;
}

/** The widest single word of `text` at the present font. */
function widestWord(g: Ctx, text: string): number {
  let w = 0;
  for (const word of text.split(/\s+/)) w = Math.max(w, g.measureText(word).width);
  return w;
}

type Pen = {
  g: Ctx;
  style: SheetStyle;
  /** The drawing's width in its own units, for mirroring. */
  width: number;
  font(weight: number, size: number): void;
  /** The typed hand. */
  mono(weight: number, size: number): void;
  spacing(px: number): void;
  /** Text starting at `x` from the leading edge (the left, or the right under rtl). */
  text(s: string, x: number, y: number): void;
  /** A box `w` wide starting `x` from the leading edge. */
  rect(x: number, y: number, w: number, h: number): void;
};

const STRONG = /[A-Za-z\u00C0-\u024F\u0370-\u03FF\u0400-\u052F]|([\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFC])/;

/** The direction a run of text reads in: that of its first strong letter, or the sheet's when it has none. */
export function runDirection(text: string, rtl: boolean): 'ltr' | 'rtl' {
  const m = STRONG.exec(text);
  return m ? (m[1] ? 'rtl' : 'ltr') : rtl ? 'rtl' : 'ltr';
}

function pen(g: Ctx, style: SheetStyle, width: number): Pen {
  const rtl = style.rtl;
  g.direction = rtl ? 'rtl' : 'ltr';
  g.textAlign = rtl ? 'right' : 'left';
  g.textBaseline = 'alphabetic';
  const spaced = g as Ctx & { letterSpacing?: string };
  return {
    g,
    style,
    width,
    font: (weight, size) => {
      g.font = `${weight} ${size}px ${style.font}`;
    },
    mono: (weight, size) => {
      g.font = `${weight} ${size}px ${style.mono}`;
    },
    // letterspacing breaks joined scripts, so it is left off under rtl
    spacing: (px) => {
      if ('letterSpacing' in spaced) spaced.letterSpacing = rtl ? '0px' : `${px}px`;
    },
    // each run is ordered by its own first strong letter, as `dir="auto"` does in the document: an English title on
    // an Arabic sheet keeps its full stop at its end. The sheet's direction still decides which edge it starts from.
    text: (s, x, y) => {
      g.direction = runDirection(s, rtl);
      g.fillText(s, rtl ? width - x : x, y);
    },
    rect: (x, y, w, h) => g.fillRect(rtl ? width - x - w : x, y, w, h),
  };
}

const label = (s: string, rtl: boolean): string => (rtl ? s : s.toLocaleUpperCase());

/** The ground, the kind in small capitals and the rule under it: the placard every small sheet shares. */
function sheetHead(p: Pen, kind: string, room = 472): void {
  const { g, style } = p;
  g.fillStyle = style.paper;
  g.fillRect(0, 0, SHEET_PX_W, SHEET_PX_H);
  if (kind) {
    // typed lines are in ink: measured as drawn under the room's light, the lighter greys fell below 4.5:1 (REFERENCES.md)
    g.fillStyle = style.ink;
    p.mono(M_LABEL, 30);
    p.spacing(1.6);
    p.text(clipText(g, label(kind, style.rtl), room), 44, 78);
    p.spacing(0);
  }
  g.fillStyle = style.rule;
  p.rect(44, 108, 472, 3);
}

/**
 * The marks of a sheet's role, drawn in ink in shapes that survive distance and a lit wall (never colour, and none is
 * a letter, so none depends on the sheet's size or language):
 *  - `place` (a sheet that travels to another list): a double rule down its leading edge, two bars 12 px apart, the
 *    spine of a book;
 *  - `choice` (a sort or a filter): an empty box at the trailing end of the kind line, with a cross through it when it
 *    is the one in force (and the title ruled round besides, `drawSheet`);
 *  - `back` (the way back and the sheets held lately): a black turned corner, a right triangle in the top trailing
 *    corner.
 * A leaf (a paper, a researcher) has none: it is the sheet that opens.
 */
export type SheetRole = 'place' | 'choice' | 'back';
/** The kind line gives way to the choice's box and the turned corner. */
const MARK_ROOM = 380;
function roleMark(p: Pen, role: SheetRole | undefined, current: boolean): void {
  if (!role) return;
  const { g, style } = p;
  g.fillStyle = style.ink;
  const mx = (x: number): number => (style.rtl ? SHEET_PX_W - x : x);
  if (role === 'place') {
    p.rect(10, 0, 7, SHEET_PX_H);
    p.rect(26, 0, 7, SHEET_PX_H);
  } else if (role === 'choice') {
    const x = 462;
    const y = 30;
    const side = 56;
    const line = 6;
    p.rect(x, y, side, line);
    p.rect(x, y + side - line, side, line);
    p.rect(x, y, line, side);
    p.rect(x + side - line, y, line, side);
    if (current) {
      g.strokeStyle = style.ink;
      g.lineWidth = line;
      g.lineCap = 'butt';
      g.beginPath();
      g.moveTo(mx(x + 9), y + 9);
      g.lineTo(mx(x + side - 9), y + side - 9);
      g.moveTo(mx(x + side - 9), y + 9);
      g.lineTo(mx(x + 9), y + side - 9);
      g.stroke();
    }
  } else {
    g.beginPath();
    g.moveTo(mx(SHEET_PX_W), 0);
    g.lineTo(mx(SHEET_PX_W - 92), 0);
    g.lineTo(mx(SHEET_PX_W), 92);
    g.closePath();
    g.fill();
  }
}

function begin(g: Ctx, scale: number): void {
  g.setTransform(scale, 0, 0, scale, 0, 0);
}

/**
 * The ring of the sheet that holds keyboard focus, drawn over the finished sheet: a 5 px rule in ink with a thin line
 * of paper outside it, 14 px in from the edge. Ink on paper is 16.9:1, so it holds against any sheet whatever is
 * printed on it. It is part of the sheet's drawing, so it turns, falls and hangs with it.
 */
export function drawFocusRing(g: Ctx, scale: number, style: SheetStyle): void {
  begin(g, scale);
  const box = (inset: number, line: number, colour: string): void => {
    g.fillStyle = colour;
    g.fillRect(inset, inset, SHEET_PX_W - 2 * inset, line);
    g.fillRect(inset, SHEET_PX_H - inset - line, SHEET_PX_W - 2 * inset, line);
    g.fillRect(inset, inset, line, SHEET_PX_H - 2 * inset);
    g.fillRect(SHEET_PX_W - inset - line, inset, line, SHEET_PX_H - 2 * inset);
  };
  box(14, 11, style.paper);
  box(17, 5, style.ink);
}

/** Paper and nothing else: a sheet of a place that is on its way. */
export function drawBlank(g: Ctx, scale: number, style: SheetStyle): void {
  begin(g, scale);
  g.fillStyle = style.paper;
  g.fillRect(0, 0, SHEET_PX_W, SHEET_PX_H);
}

/**
 * A record's small sheet: kind, title, the note under it when there is room, and the meta line at the foot. `current`
 * rules a box round the title (a shape, not a colour: the choice in force). A `blank` record is paper only and a
 * `large` one is the name large with its line under it.
 */
export function drawSheet(g: Ctx, scale: number, style: SheetStyle, record: SiloRecord, current = false, role?: SheetRole): void {
  if (record.blank) return drawBlank(g, scale, style);
  if (record.large) return drawSectionSheet(g, scale, style, record.title, record.note || record.meta, role);
  begin(g, scale);
  const p = pen(g, style, SHEET_PX_W);
  sheetHead(p, record.kind, role === 'choice' || role === 'back' ? MARK_ROOM : 472);
  roleMark(p, role, current);
  const width = role === 'place' ? 460 : 472;
  // the typed lines are set heavy: at the size a far row is drawn, a regular stroke blurs to grey whatever its ink
  p.mono(M_LABEL, 36);
  const meta = record.meta ? wrapLines(g, record.meta, width, 2) : [];
  const floor = meta.length ? 700 - 42 - 14 : 730;
  // the title: the largest of three sizes whose lines fit above the meta
  const sizes: [number, number, number][] = [
    [62, 70, 194],
    [49, 57, 182],
    [40, 47, 172],
  ];
  let pick = sizes[sizes.length - 1]!;
  let lines: string[] = [];
  const start = record.title.length > 54 ? 1 : 0;
  for (let i = start; i < sizes.length; i++) {
    const s = sizes[i]!;
    p.font(W_TITLE, s[0]);
    const room = Math.max(1, Math.floor((floor - s[2]) / s[1]) + 1);
    const ls = wrapLines(g, record.title, width);
    pick = s;
    lines = ls;
    if (ls.length <= room && widestWord(g, record.title) <= width) break;
    if (i === sizes.length - 1) lines = wrapLines(g, record.title, width, room);
  }
  g.fillStyle = style.ink;
  p.font(W_TITLE, pick[0]);
  let y = pick[2];
  for (const l of lines) {
    p.text(l, 44, y);
    y += pick[1];
  }
  if (current) {
    const top = pick[2] - pick[0] * 0.92 - 12;
    const bottom = y - pick[1] + pick[0] * 0.3 + 10;
    for (const [x, yy, w, hh] of [
      [34, top, 492, 3],
      [34, bottom - 3, 492, 3],
      [34, top, 3, bottom - top],
      [523, top, 3, bottom - top],
    ] as const) p.rect(x, yy, w, hh);
  }
  if (record.note) {
    const top = y - pick[1] + 50;
    const room = Math.floor((floor - top) / 44) + 1;
    if (room >= 1) {
      g.fillStyle = style.ink;
      p.font(W_TITLE, 35);
      wrapLines(g, record.note, width, Math.min(3, room)).forEach((l, i) => p.text(l, 44, top + i * 44));
    }
  }
  if (meta.length) {
    g.fillStyle = style.ink;
    p.mono(M_LABEL, 36);
    meta.forEach((l, i) => p.text(l, 44, 700 + i * 42));
  }
}

/** The title sheet of a place: its title large and the line under it. The same hand as a place's sheet in the lobby. */
export const drawTitleSheet = (g: Ctx, scale: number, style: SheetStyle, title: string, line: string): void =>
  drawSectionSheet(g, scale, style, title, line, undefined, true);

/** A sheet that names a place: its name large, one line under it. */
export function drawSectionSheet(g: Ctx, scale: number, style: SheetStyle, name: string, line: string, role?: SheetRole, title = false): void {
  begin(g, scale);
  const p = pen(g, style, SHEET_PX_W);
  sheetHead(p, '');
  roleMark(p, role, false);
  const width = role === 'place' ? 464 : 476;
  // the title sheet of a place is the clearest sheet in the frame: its name is set larger than any other sheet's
  let size = title ? (name.length > 7 ? 100 : 124) : name.length > 7 ? 84 : 104;
  p.font(W_TITLE, size);
  while (size > 52 && widestWord(g, name) > width) {
    size -= 4;
    p.font(W_TITLE, size);
  }
  // The whole name is printed: the size goes down until it wraps into the room above the line, and only a name that
  // does not fit even at the smallest size is cut (and then by an ellipsis, as everywhere).
  const room = title ? 360 : 330;
  let lines = wrapLines(g, name, width);
  while (size > 36 && lines.length * Math.round(size * 1.06) > room) {
    size -= 4;
    p.font(W_TITLE, size);
    lines = wrapLines(g, name, width);
  }
  lines = wrapLines(g, name, width, Math.max(3, Math.floor(room / Math.round(size * 1.06))));
  const lh = Math.round(size * 1.06);
  g.fillStyle = style.ink;
  let y = 250;
  for (const l of lines) {
    p.text(l, 40, y);
    y += lh;
  }
  if (line) {
    g.fillStyle = style.ink;
    p.font(W_TEXT, 40);
    wrapLines(g, line, 472, 3).forEach((l, i) => p.text(l, 44, y - lh + 66 + i * 48));
  }
}

/**
 * The blank sheet. At rest it carries the page's label and whatever was last typed. While it is held at the reader
 * it shows the typed text with a caret, and the busy line at the foot when results are on their way.
 */
export function drawSearchSheet(g: Ctx, scale: number, style: SheetStyle, search: SiloSearch, caretOn: boolean): void {
  begin(g, scale);
  const p = pen(g, style, SHEET_PX_W);
  sheetHead(p, search.label);
  const text = search.text;
  const big = text.length < 36;
  const size = big ? 62 : 46;
  const lh = big ? 70 : 54;
  g.fillStyle = style.ink;
  p.font(W_TITLE, size);
  const lines = text ? wrapLines(g, text, 472, 8) : [];
  lines.forEach((l, i) => p.text(l, 44, 186 + i * lh));
  if (search.active ? caretOn : !text) {
    const last = lines[lines.length - 1] ?? '';
    const run = text ? g.measureText(last + (/\s$/.test(text) ? ' ' : '')).width + 5 : 0;
    // words that read the other way from the sheet end at the edge they start from, so the caret stands there
    const along = runDirection(last, style.rtl) === (style.rtl ? 'rtl' : 'ltr');
    p.rect(along ? 44 + run : 36, 186 + Math.max(0, lines.length - 1) * lh - (big ? 52 : 40), 3, big ? 62 : 48);
  }
  if (search.active && search.busy) {
    g.fillStyle = style.ink;
    p.font(W_TEXT, 31);
    wrapLines(g, search.busy, 472, 2).forEach((l, i) => p.text(l, 44, 700 + i * 38));
  }
}

/**
 * Poured concrete, as two tiles that repeat: colour and relief. Cloudy cement, the lines between lifts, the joints
 * between panels, a tie hole at the middle of each panel with a run of water under it, and air pockets.
 * `size` is the tile's side in pixels (1024, or 512 on a weak device); every measure scales with it.
 */
export function concreteMaps(size: number): { albedo: HTMLCanvasElement; normal: HTMLCanvasElement } {
  const S = size;
  const k = S / 1024;
  const rnd = mulberry32(1971);
  const h = new Float32Array(S * S);
  const al = new Float32Array(S * S);
  const oct: [number, number][] = [
    [4, 0.42],
    [8, 0.24],
    [16, 0.14],
    [64, 0.1],
    [256, 0.1],
  ];
  const grids = oct.map(([n]) => {
    const a = new Float32Array(n * n);
    for (let i = 0; i < a.length; i++) a[i] = rnd();
    return a;
  });
  const sm = (t: number) => t * t * (3 - 2 * t);
  const noise = (x: number, y: number, o: number): number => {
    const n = oct[o]![0];
    const a = grids[o]!;
    const fx = (x / S) * n;
    const fy = (y / S) * n;
    const x0 = Math.floor(fx) % n;
    const y0 = Math.floor(fy) % n;
    const tx = sm(fx % 1);
    const ty = sm(fy % 1);
    const x1 = (x0 + 1) % n;
    const y1 = (y0 + 1) % n;
    const p = a[y0 * n + x0]! + (a[y0 * n + x1]! - a[y0 * n + x0]!) * tx;
    const q = a[y1 * n + x0]! + (a[y1 * n + x1]! - a[y1 * n + x0]!) * tx;
    return p + (q - p) * ty;
  };
  const lift = 256 * k;
  const panel = 512 * k;
  const liftW = Math.max(1.5, 3 * k);
  const panelW = Math.max(1.5, 2 * k);
  for (let y = 0; y < S; y++) {
    for (let x = 0; x < S; x++) {
      let n = 0;
      for (let o = 0; o < oct.length; o++) n += noise(x, y, o) * oct[o]![1];
      let hv = n + Math.sin((x / k) * 0.8 + noise(x, y, 2) * 18) * 0.012;
      let a = 0.86 + 0.42 * (n - 0.5) + (rnd() - 0.5) * 0.022;
      const ly = y % lift;
      const dl = Math.min(ly, lift - ly);
      if (dl < liftW) {
        hv -= 0.3 * (1 - dl / liftW);
        a *= 0.74 + (0.26 * dl) / liftW;
      }
      const lx = x % panel;
      const dx = Math.min(lx, panel - lx);
      if (dx < panelW) {
        hv -= 0.32 * (1 - dx / panelW);
        a *= 0.72 + (0.28 * dx) / panelW;
      }
      h[y * S + x] = hv;
      al[y * S + x] = a;
    }
  }
  const pit = (cx: number, cy: number, r: number, d: number, dark: number) => {
    for (let yy = -r; yy <= r; yy++) {
      for (let xx = -r; xx <= r; xx++) {
        const q = Math.hypot(xx, yy) / r;
        if (q < 1) {
          const i = mod(cy + yy, S) * S + mod(cx + xx, S);
          h[i] = h[i]! - d * (1 - q * q);
          al[i] = al[i]! * (dark + (1 - dark) * q);
        }
      }
    }
  };
  for (let j = 0; j < 4; j++) {
    for (let i = 0; i < 4; i++) {
      const cx = Math.round((128 + i * 256) * k);
      const cy = Math.round((128 + j * 256) * k);
      pit(cx, cy, Math.max(3, Math.round(9 * k)), 0.7, 0.4);
      const len = (120 + rnd() * 130) * k;
      const w = (5 + rnd() * 5) * k;
      for (let yy = Math.round(8 * k); yy < len; yy++) {
        for (let xx = -Math.round(w * 2); xx <= Math.round(w * 2); xx++) {
          const at = mod(cy + yy, S) * S + mod(cx + xx + Math.round(Math.sin(yy / (30 * k)) * 2 * k), S);
          al[at] = al[at]! * (1 - 0.2 * (1 - yy / len) * Math.exp((-xx * xx) / (w * w)));
        }
      }
    }
  }
  const pockets = Math.round(320 * k * k);
  for (let i = 0; i < pockets; i++) {
    pit(Math.floor(rnd() * S), Math.floor(rnd() * S), 1 + Math.floor(rnd() * 3), 0.2, 0.72);
  }
  const c = makeCanvas(S, S);
  const n = makeCanvas(S, S);
  const ci = c.ctx.createImageData(S, S);
  const ni = n.ctx.createImageData(S, S);
  // the relief's slope is measured across the same distance at either size
  const slope = 4 / k;
  for (let y = 0; y < S; y++) {
    for (let x = 0; x < S; x++) {
      const i = y * S + x;
      const a = Math.max(0, Math.min(1.25, al[i]!));
      ci.data[i * 4] = Math.min(255, 214 * a);
      ci.data[i * 4 + 1] = Math.min(255, 213 * a);
      ci.data[i * 4 + 2] = Math.min(255, 208 * a);
      ci.data[i * 4 + 3] = 255;
      const dx = (h[y * S + mod(x - 1, S)]! - h[y * S + mod(x + 1, S)]!) * slope;
      const dy = (h[mod(y + 1, S) * S + x]! - h[mod(y - 1, S) * S + x]!) * slope;
      const l = 1 / Math.hypot(dx, dy, 1);
      ni.data[i * 4] = (dx * l * 0.5 + 0.5) * 255;
      ni.data[i * 4 + 1] = (dy * l * 0.5 + 0.5) * 255;
      ni.data[i * 4 + 2] = (l * 0.5 + 0.5) * 255;
      ni.data[i * 4 + 3] = 255;
    }
  }
  c.ctx.putImageData(ci, 0, 0);
  n.ctx.putImageData(ni, 0, 0);
  return { albedo: c.canvas, normal: n.canvas };
}

/**
 * Long runs of weathering down the shaft, dark and pale, so no two stretches of wall look alike. Each run is laid
 * as a few offset passes, which softens its edges without the canvas blur filter some browsers lack.
 */
export function stainsCanvas(width: number, height: number): HTMLCanvasElement {
  const { canvas, ctx: g } = makeCanvas(width, height);
  const k = width / 1024;
  const rnd = mulberry32(40);
  for (let i = 0; i < 170; i++) {
    const x = rnd() * 1024;
    const y = rnd() * 1900;
    const len = 120 + rnd() * 620;
    const w = 3 + rnd() * 24;
    const a = (0.05 + rnd() * 0.2) * (0.35 + (0.65 * y) / 2048);
    const tone = rnd() < 0.22 ? '236,238,236' : '14,16,18';
    const blur = 1 + w / 6;
    const passes = 7;
    for (let j = 0; j < passes; j++) {
      const off = (j / (passes - 1) - 0.5) * blur * 3;
      const share = (1 - Math.abs(j / (passes - 1) - 0.5) * 1.4) / 4.5;
      const gr = g.createLinearGradient(0, (y - blur) * k, 0, (y + len) * k);
      gr.addColorStop(0, `rgba(${tone},0)`);
      gr.addColorStop(Math.min(0.2, (blur * 2) / len), `rgba(${tone},${a * share})`);
      gr.addColorStop(1, `rgba(${tone},0)`);
      g.fillStyle = gr;
      g.fillRect((x + off) * k, (y - blur) * k, w * k, (len + blur) * k);
    }
  }
  return canvas;
}

/** The name's paint: a white that has gone grey. Every pixel of the patch carries it, so its edges do not fringe. */
const NAME_PAINT: readonly [number, number, number] = [232, 230, 220];

/**
 * The site's name as old paint on the concrete: one line in the sheets' own face, as large as the patch takes,
 * centred on it. The paint has worn. `grain(u, v)` is the concrete's
 * own tone under a point of the patch (`u` from the left and `v` from the top, 0 to 1; about 0.86 on a plain
 * stretch, lower in a joint, a tie hole or an air pocket). The paint is thin where the concrete is dark and gone
 * from its joints and pits, and it is rubbed away in patches and specks besides, so the letters carry the wall's
 * texture. The drawing is the paint's colour everywhere, and the letters are in its alpha. The smaller words beside
 * the name are painted by the same hand, with a smaller `fill` (the letters' share of the patch's height).
 */
/** A painted word that holds keyboard focus: a box of ink inside a box of paper round its patch, over the paint. */
export function drawWordRing(g: Ctx, width: number, height: number): void {
  g.setTransform(1, 0, 0, 1, 0, 0);
  for (const [inset, line, colour] of [
    [3, 8, '#f5f4ee'],
    [6, 4, '#131311'],
  ] as const) {
    g.fillStyle = colour;
    g.fillRect(inset, inset, width - 2 * inset, line);
    g.fillRect(inset, height - inset - line, width - 2 * inset, line);
    g.fillRect(inset, inset, line, height - 2 * inset);
    g.fillRect(width - inset - line, inset, line, height - 2 * inset);
  }
}

export function drawWallName(
  g: Ctx,
  width: number,
  height: number,
  text: string,
  font: string,
  rtl: boolean,
  grain: (u: number, v: number) => number,
  fill = NAME_FILL,
  wear = 1,
): void {
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.clearRect(0, 0, width, height);
  g.direction = runDirection(text, rtl);
  g.textAlign = 'center';
  g.textBaseline = 'alphabetic';
  let size = Math.round(height);
  for (;;) {
    g.font = `${W_LABEL} ${size}px ${font}`;
    const m = g.measureText(text);
    const tall = m.actualBoundingBoxAscent + m.actualBoundingBoxDescent;
    if (size <= 8 || (m.width <= width * 0.96 && tall <= height * fill)) break;
    size -= 2;
  }
  const m = g.measureText(text);
  g.fillStyle = '#fff';
  g.fillText(text, width / 2, (height + m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2);

  // the wear
  const img = g.getImageData(0, 0, width, height);
  const d = img.data;
  const rnd = mulberry32(1879);
  const cell = height / 5;
  const nx = Math.ceil(width / cell) + 2;
  const ny = Math.ceil(height / cell) + 2;
  const rub = new Float32Array(nx * ny);
  for (let i = 0; i < rub.length; i++) rub[i] = rnd();
  const sm = (t: number) => (t <= 0 ? 0 : t >= 1 ? 1 : t * t * (3 - 2 * t));
  for (let y = 0; y < height; y++) {
    const fy = y / cell;
    const y0 = Math.floor(fy);
    const ty = sm(fy - y0);
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      const cover = (d[i + 3] ?? 0) / 255;
      d[i] = NAME_PAINT[0];
      d[i + 1] = NAME_PAINT[1];
      d[i + 2] = NAME_PAINT[2];
      const speck = rnd();
      if (cover === 0) continue;
      const fx = x / cell;
      const x0 = Math.floor(fx);
      const tx = sm(fx - x0);
      const p = rub[y0 * nx + x0]! + (rub[y0 * nx + x0 + 1]! - rub[y0 * nx + x0]!) * tx;
      const q = rub[(y0 + 1) * nx + x0]! + (rub[(y0 + 1) * nx + x0 + 1]! - rub[(y0 + 1) * nx + x0]!) * tx;
      const rubbed = 0.5 + 0.5 * sm((p + (q - p) * ty - 0.2) / 0.42);
      const took = 0.12 + 0.88 * sm((grain((x + 0.5) / width, (y + 0.5) / height) - 0.6) / 0.22);
      const grit = speck < 0.05 ? 0.35 : 0.82 + 0.18 * speck;
      // `wear` 1 is the paint as the wall wore it; less keeps the stroke's core near full, so the letters are read
      // against the concrete (4.5:1 as drawn, REFERENCES.md) and the wear stays in their edges
      const k = (v: number): number => 1 - wear * (1 - v);
      d[i + 3] = Math.round(255 * cover * k(rubbed) * k(took) * k(grit) * 0.97);
    }
  }
  g.putImageData(img, 0, 0);
}

/** A soft round glow: the light at the top of the shaft, and each mote of dust. */
export function glowCanvas(size = 256): HTMLCanvasElement {
  const { canvas, ctx: g } = makeCanvas(size, size);
  const r = size / 2;
  const gr = g.createRadialGradient(r, r, 0, r, r, r);
  gr.addColorStop(0, 'rgba(255,255,255,1)');
  gr.addColorStop(0.25, 'rgba(255,255,255,.6)');
  gr.addColorStop(1, 'rgba(255,255,255,0)');
  g.fillStyle = gr;
  g.fillRect(0, 0, size, size);
  return canvas;
}

/** The column of haze under the opening: bright at the top, gone by the bottom. */
export function hazeCanvas(): HTMLCanvasElement {
  const { canvas, ctx: g } = makeCanvas(8, 256);
  const gr = g.createLinearGradient(0, 0, 0, 256);
  gr.addColorStop(0, 'rgba(255,255,255,.7)');
  gr.addColorStop(0.6, 'rgba(255,255,255,.14)');
  gr.addColorStop(1, 'rgba(255,255,255,0)');
  g.fillStyle = gr;
  g.fillRect(0, 0, 8, 256);
  return canvas;
}

/** The soft shadow a sheet throws on the concrete: a dark box with edges that fall away over 18 pixels. */
export function shadowCanvas(): HTMLCanvasElement {
  const { canvas, ctx: g } = makeCanvas(128, 128);
  // eighteen boxes, each one pixel inside the last, add up to a dark middle with edges that fall away
  for (let i = 0; i < 18; i++) {
    g.fillStyle = 'rgba(0,0,0,.16)';
    const inset = 9 + i;
    g.fillRect(inset, inset - 2, 128 - inset * 2, 128 - inset * 2 + 4);
  }
  return canvas;
}

/** The darkening toward the frame's edges, centred a quarter of the way down, as the approved picture had it. */
export function vignetteCanvas(size = 256): HTMLCanvasElement {
  const { canvas, ctx: g } = makeCanvas(size, size);
  // an ellipse through the farthest corner: half the width and 74% of the height, times the square root of two
  const rx = 0.5 * Math.SQRT2 * size;
  const ry = 0.74 * Math.SQRT2 * size;
  g.translate(size / 2, size * 0.26);
  g.scale(rx, ry);
  const gr = g.createRadialGradient(0, 0, 0, 0, 0, 1);
  gr.addColorStop(0, 'rgba(2,3,4,0)');
  gr.addColorStop(0.3, 'rgba(2,3,4,0)');
  gr.addColorStop(1, 'rgba(2,3,4,.62)');
  g.fillStyle = gr;
  g.fillRect(-2, -2, 4, 4);
  return canvas;
}
