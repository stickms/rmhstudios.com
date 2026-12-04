/**
 * The floor's shared arithmetic (Sprint 16, feature 05; REF-F14, F16, F17, F18, F19). Pure functions, no DOM: the strip's
 * tile rows, the grid's lines, the ink steps by distance, the pool of light, the band boundaries and the seeded pulse
 * choices. `ribbon`, `grid`, `bands`, `pulses` and `holes` each draw from these, so a tile row means the same row in
 * every family and the floor is the same on every visit.
 */
import {
  GRID_MAJORS,
  GRID_MINORS,
  GRID_MIN_SPACING,
  INK_FAR,
  INK_NEAR,
  SEGMENTS,
  WINDOW_ABOVE,
  WINDOW_BELOW,
} from '../constants';
import type { Band, Camera, Geometry, Strip, Viewport } from '../types';

// ── Tile rows ──────────────────────────────────────────────────────────────────────────────────────────────────────

/** Tiles over the window: SEGMENTS tiles cover the window with two tiles of slack, so a scroll never shows a gap. */
export const TILE_SLACK = 2;
/** The widest a tile is drawn, in viewport widths (a tile farther away than this reaches its edge less far). */
export const MAX_REACH = 4;

/** One tile's height, px. */
export function tileHeight(vh: number): number {
  return ((WINDOW_ABOVE + WINDOW_BELOW) * vh) / (SEGMENTS - TILE_SLACK);
}

/** The first tile index of the window (tile `k` covers document rows k·segH .. (k+1)·segH). */
export function firstTile(scrollY: number, vh: number): number {
  return Math.floor((scrollY - WINDOW_ABOVE * vh) / tileHeight(vh));
}

/** The pool slot a tile index lives in. A tile keeps its slot while it is in the window, so nothing is recreated. */
export function slotOf(k: number): number {
  return ((k % SEGMENTS) + SEGMENTS) % SEGMENTS;
}

export interface TileRow {
  k: number;
  slot: number;
  y: number;
  h: number;
}

/** The tile rows of the window that lie inside `[top, bottom]`, at most SEGMENTS of them, top to bottom. */
export function tileRows(vp: Viewport, top: number, bottom: number): TileRow[] {
  const segH = tileHeight(vp.h);
  const k0 = firstTile(vp.scrollY, vp.h);
  const rows: TileRow[] = [];
  for (let k = k0; k < k0 + SEGMENTS; k += 1) {
    const y = k * segH;
    if (y + segH <= top || y >= bottom) continue;
    rows.push({ k, slot: slotOf(k), y, h: segH });
  }
  return rows;
}

/** A tile row as the camera sees it. */
export interface TileView {
  /** Horizontal scale at the tile's middle, and the vertical foreshortening across its height. */
  scale: number;
  scaleY: number;
  depth: number;
  visible: boolean;
}

export function viewTile(geometry: Geometry, cam: Camera, vp: Viewport, row: TileRow): TileView {
  const cx = vp.w / 2;
  const mid = geometry.project(cx, row.y + row.h / 2, 0, cam, vp);
  if (!mid.visible || !(mid.scale > 0)) return { scale: 0, scaleY: 0, depth: mid.depth, visible: false };
  const a = geometry.project(cx, row.y, 0, cam, vp);
  const b = geometry.project(cx, row.y + row.h, 0, cam, vp);
  const scaleY = row.h > 0 ? Math.abs(b.y - a.y) / row.h : mid.scale;
  return { scale: mid.scale, scaleY, depth: mid.depth, visible: true };
}

/**
 * How far a tile reaches either side of the viewport's middle, document px, so its projection meets the viewport's
 * edges (V-17): the far field is foreshortened, so the sheet there must be drawn wider than the document. Rounded up to
 * a quarter of a viewport so the width changes rarely, and capped.
 */
export function halfReach(vw: number, scale: number): number {
  if (!(scale > 0)) return vw / 2;
  const need = vw / 2 / Math.min(1, scale);
  const step = vw / 4;
  return Math.min(MAX_REACH * vw, Math.max(vw / 2, Math.ceil(need / step) * step));
}

// ── The grid ───────────────────────────────────────────────────────────────────────────────────────────────────────

/** The width of one major cell: the strip's width over GRID_MAJORS (the grid is square, so rows use it too). */
export function cellSize(strip: Strip): number {
  return Math.max(8, (strip.right - strip.left) / GRID_MAJORS);
}

/** Ink steps by distance (F16 adapted): 0 near, 1 the step to the border token, 2 far, where only majors remain. */
export type InkStep = 0 | 1 | 2;

/**
 * The reference's fog runs 11.3 H to 12.9 H over a world many screens deep. The flyover draws a window of
 * WINDOW_ABOVE viewport heights behind the reader, so the same two numbers are laid over the window's depth: the sheet's
 * depth from the camera, in viewport heights, is scaled so the window's far end sits at INK_FAR.
 */
export const FOG_PER_H = INK_FAR / (WINDOW_ABOVE + 1);

export function fogDistance(depth: number, vh: number): number {
  return vh > 0 ? (depth / vh) * FOG_PER_H : 0;
}

export function inkStep(fog: number): InkStep {
  if (fog >= INK_FAR) return 2;
  if (fog >= INK_NEAR) return 1;
  return 0;
}

/** The pool of light under the reader: ±POOL_HALF viewport heights of the focus row. */
export const POOL_HALF = 0.35;
/** The focus row must move this many viewport heights before the pool is redrawn. */
export const POOL_STEP = 0.1;

export function poolRange(focusY: number, vh: number): { top: number; bottom: number } {
  return { top: focusY - POOL_HALF * vh, bottom: focusY + POOL_HALF * vh };
}

/** A tile is in the pool when its middle is. */
export function inPool(row: { y: number; h: number }, focusY: number, vh: number): boolean {
  const r = poolRange(focusY, vh);
  const mid = row.y + row.h / 2;
  return mid >= r.top && mid <= r.bottom;
}

/** The focus row snapped to the pool's step: it changes only when the focus has moved POOL_STEP viewport heights. */
export function poolFocus(focusY: number, vh: number): number {
  const step = POOL_STEP * vh;
  return step > 0 ? Math.round(focusY / step) * step : focusY;
}

export interface GridSpec {
  /** The tile's rectangle, document px. */
  x: number;
  y: number;
  w: number;
  h: number;
  /** The strip's left edge and top, and the major cell: the grid's origin and pitch. */
  originX: number;
  originY: number;
  cell: number;
  pool: boolean;
  step: InkStep;
  minorCols: boolean;
  minorRows: boolean;
}

export interface GridPaths {
  minor: string;
  major: string;
  majorFar: string;
  diag: string;
  poolMinor: string;
  poolMajor: string;
}

/** Lines are dropped where their projected spacing falls under GRID_MIN_SPACING. */
export function spacingVisible(spacing: number, scale: number): boolean {
  return spacing * scale >= GRID_MIN_SPACING;
}

/** The most vertical lines one tile carries (the spacing cull keeps a wide, near tile from exceeding it). */
const MAX_LINES = 700;

const n1 = (v: number): string => String(Math.round(v * 10) / 10);

/** Multiples of `pitch` (from `origin`) inside `[lo, hi]`, as integer indices. */
function indices(origin: number, pitch: number, lo: number, hi: number): [number, number] {
  return [Math.ceil((lo - origin) / pitch - 1e-9), Math.floor((hi - origin) / pitch + 1e-9)];
}

/**
 * The lines of one floor tile, in the tile's own coordinates (its top-left is 0,0), as SVG path data per ink class.
 * Majors are the strip's width over GRID_MAJORS apart, minors GRID_MINORS to a major, and diagonals pass through every
 * major crossing. In the pool the majors are the ink and the minors the muted ink; in the far step only majors remain.
 */
export function gridPaths(spec: GridSpec): GridPaths {
  const out: GridPaths = { minor: '', major: '', majorFar: '', diag: '', poolMinor: '', poolMajor: '' };
  const { x, y, w, h, originX, originY, cell } = spec;
  const minorPitch = cell / GRID_MINORS;
  const majorKey: keyof GridPaths = spec.pool ? 'poolMajor' : spec.step === 0 ? 'major' : 'majorFar';
  const minorKey: keyof GridPaths = spec.pool ? 'poolMinor' : 'minor';
  const wantMinor = spec.step < 2 || spec.pool;
  const lines: Record<keyof GridPaths, string[]> = {
    minor: [],
    major: [],
    majorFar: [],
    diag: [],
    poolMinor: [],
    poolMajor: [],
  };

  // Columns (vertical lines), left to right.
  const [c0, c1] =
    spec.minorCols && wantMinor ? indices(originX, minorPitch, x, x + w) : indices(originX, cell, x, x + w);
  const colStep = spec.minorCols && wantMinor ? 1 : GRID_MINORS;
  const first = spec.minorCols && wantMinor ? c0 : c0 * GRID_MINORS;
  const last = spec.minorCols && wantMinor ? c1 : c1 * GRID_MINORS;
  let count = 0;
  for (let i = first; i <= last && count < MAX_LINES; i += colStep, count += 1) {
    const px = originX + (i * cell) / GRID_MINORS - x;
    const major = i % GRID_MINORS === 0;
    lines[major ? majorKey : minorKey].push(`M${n1(px)} 0V${n1(h)}`);
  }

  // Rows (horizontal lines): at fixed document rows from the strip's top, so they do not swim with the window.
  const [r0, r1] =
    spec.minorRows && wantMinor ? indices(originY, minorPitch, y, y + h) : indices(originY, cell, y, y + h);
  const rowStep = spec.minorRows && wantMinor ? 1 : GRID_MINORS;
  const rFirst = spec.minorRows && wantMinor ? r0 : r0 * GRID_MINORS;
  const rLast = spec.minorRows && wantMinor ? r1 : r1 * GRID_MINORS;
  for (let j = rFirst; j <= rLast; j += rowStep) {
    const py = originY + (j * cell) / GRID_MINORS - y;
    const major = j % GRID_MINORS === 0;
    lines[major ? majorKey : minorKey].push(`M0 ${n1(py)}H${n1(w)}`);
  }

  // Diagonals through the major crossings: x − y and x + y are constant along them, at every cell of the lattice.
  if (spec.step < 2) {
    const dMinus = originX - originY;
    const [m0, m1] = indices(dMinus, cell, x - (y + h), x + w - y);
    for (let m = m0; m <= m1 && m1 - m0 < MAX_LINES; m += 1) {
      const u = dMinus + m * cell; // x − y = u
      lines.diag.push(`M${n1(u + y - x)} 0L${n1(u + y + h - x)} ${n1(h)}`);
    }
    const dPlus = originX + originY;
    const [p0, p1] = indices(dPlus, cell, x + y, x + w + y + h);
    for (let m = p0; m <= p1 && p1 - p0 < MAX_LINES; m += 1) {
      const u = dPlus + m * cell; // x + y = u
      lines.diag.push(`M${n1(u - y - x)} 0L${n1(u - y - h - x)} ${n1(h)}`);
    }
  }

  for (const key of Object.keys(out) as Array<keyof GridPaths>) out[key] = lines[key].join('');
  return out;
}

// ── Bands ──────────────────────────────────────────────────────────────────────────────────────────────────────────

export interface BandLayout {
  /** The document row each band starts at: the first band's own start, then the midpoint between neighbours. */
  boundaries: number[];
  tones: Array<0 | 1>;
  /** Where the last band ends. */
  end: number;
}

/**
 * Band boundaries (F19): a band starts at the midpoint between the last row of the one before it and its own first row
 * (`end` of the one and `start` of the next), the first band at its own start. No bands: no boundaries, tone 0.
 */
export function bandLayout(bands: readonly Band[]): BandLayout {
  const boundaries: number[] = [];
  const tones: Array<0 | 1> = [];
  let end = 0;
  bands.forEach((b, i) => {
    const prev = bands[i - 1];
    boundaries.push(prev ? (prev.end + b.start) / 2 : b.start);
    tones.push(b.tone);
    end = Math.max(end, b.end);
  });
  // The boundaries must not run backwards when bands overlap.
  for (let i = 1; i < boundaries.length; i += 1) {
    const before = boundaries[i - 1] as number;
    if ((boundaries[i] as number) < before) boundaries[i] = before;
  }
  return { boundaries, tones, end };
}

/** The tone of the sheet at document row `y`. */
export function toneAt(layout: BandLayout, y: number): 0 | 1 {
  if (layout.boundaries.length === 0 || y < (layout.boundaries[0] as number) || y >= layout.end) return 0;
  let tone: 0 | 1 = 0;
  for (let i = 0; i < layout.boundaries.length; i += 1) {
    if (y >= (layout.boundaries[i] as number)) tone = layout.tones[i] as 0 | 1;
    else break;
  }
  return tone;
}

export interface ToneSegment {
  y0: number;
  y1: number;
  tone: 0 | 1;
}

/** The runs of one tone inside `[y0, y1]`: a tile that holds a band boundary is drawn in two. */
export function toneSegments(layout: BandLayout, y0: number, y1: number): ToneSegment[] {
  const cuts = [y0];
  for (const b of layout.boundaries) if (b > y0 && b < y1) cuts.push(b);
  if (layout.end > y0 && layout.end < y1) cuts.push(layout.end);
  cuts.sort((a, b) => a - b);
  cuts.push(y1);
  const segs: ToneSegment[] = [];
  for (let i = 0; i + 1 < cuts.length; i += 1) {
    const a = cuts[i] as number;
    const b = cuts[i + 1] as number;
    if (b <= a) continue;
    const tone = toneAt(layout, (a + b) / 2);
    const last = segs[segs.length - 1];
    if (last && last.tone === tone) last.y1 = b;
    else segs.push({ y0: a, y1: b, tone });
  }
  return segs;
}

// ── Seeds and pulses ───────────────────────────────────────────────────────────────────────────────────────────────

/** FNV-1a over a string: a stable 32-bit seed from the surface path. */
export function hashString(s: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i += 1) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

/** A stable number in [0, 1) from a seed and an integer. */
export function seeded(seed: number, n: number): number {
  let h = (seed ^ Math.imul(n | 0, 0x9e3779b1)) >>> 0;
  h = Math.imul(h ^ (h >>> 16), 0x85ebca6b) >>> 0;
  h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35) >>> 0;
  h = (h ^ (h >>> 16)) >>> 0;
  return h / 4294967296;
}

/** Which of the GRID_MAJORS column residues carry a pulse: floor(GRID_MAJORS / 2) of them, by a seeded shuffle. */
export function pulseResidues(seed: number): number[] {
  const order = Array.from({ length: GRID_MAJORS }, (_, i) => i);
  order.sort((a, b) => seeded(seed, 1000 + a) - seeded(seed, 1000 + b) || a - b);
  return order.slice(0, Math.floor(GRID_MAJORS / 2)).sort((a, b) => a - b);
}

export function pulseColumn(seed: number, residues: readonly number[], col: number): boolean {
  return residues.includes(((col % GRID_MAJORS) + GRID_MAJORS) % GRID_MAJORS);
}

/** A column's speed: PULSE_SPEED ±15 %. */
export function pulseSpeed(seed: number, col: number, base: number): number {
  return base * (0.85 + 0.3 * seeded(seed, 2000 + col));
}

/** The seeded phase, in px along the cycle. */
export function pulsePhase(seed: number, col: number, cycle: number): number {
  return seeded(seed, 3000 + col) * cycle;
}

/**
 * The document row of a pulse's head at `time` seconds in copy `copy`: pulses run up the page, away from the camera, and
 * repeat every `cycle` px so there is one wherever the window is.
 */
export function pulseHead(speed: number, phase: number, cycle: number, time: number, copy: number): number {
  const s = (((phase + speed * time) % cycle) + cycle) % cycle;
  return copy * cycle + (cycle - s);
}
