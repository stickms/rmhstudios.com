/**
 * Chart drawings as data: what a drawing is, how it is (de)serialised, and the geometry the layer and the pointer
 * controller share. Framework-free and DOM-free, so all of it is unit-tested.
 *
 * A drawing is anchored in (time ms, price), never in pixels or bar indexes, so it stays put through zoom, pan,
 * live bars and an interval change. Times map to the chart's horizontal "logical" index through the loaded bars:
 * inside the data by linear interpolation between the two bars around the time, outside it by the bar length.
 */
import type { Candle } from '@features/rmexchange/engine/types';

export type ToolKind = 'trend' | 'ray' | 'hline' | 'rect' | 'fib' | 'text';
/** The toolbar's tools: `select` is the pointer. */
export type Tool = 'select' | ToolKind;
export const TOOL_KINDS: readonly ToolKind[] = ['trend', 'ray', 'hline', 'rect', 'fib', 'text'];
/** Anchors each kind needs: two-point tools take two clicks (or two taps). */
export const POINTS: Record<ToolKind, 1 | 2> = { trend: 2, ray: 2, hline: 1, rect: 2, fib: 2, text: 1 };
export const FIB_LEVELS = [0, 0.236, 0.382, 0.5, 0.618, 0.786, 1] as const;
export const TEXT_MAX = 200;
/** At most this many drawings per symbol; older ones are not dropped, new ones are refused. */
export const DRAWINGS_MAX = 200;

export interface Anchor {
  /** Epoch ms. */
  t: number;
  p: number;
}

export interface Drawing {
  id: string;
  kind: ToolKind;
  points: Anchor[];
  /** Text notes only. */
  text?: string;
}

const FORMAT = 1;

export function serialize(drawings: readonly Drawing[]): string {
  return JSON.stringify({ v: FORMAT, drawings });
}

const finite = (n: unknown): n is number => typeof n === 'number' && Number.isFinite(n);

/** Reads what `serialize` wrote; anything malformed (by hand, by an old version) is dropped, never thrown. */
export function parse(raw: string | null): Drawing[] {
  if (!raw) return [];
  let data: unknown;
  try {
    data = JSON.parse(raw);
  } catch {
    return [];
  }
  const list = (data as { v?: unknown; drawings?: unknown })?.drawings;
  if ((data as { v?: unknown })?.v !== FORMAT || !Array.isArray(list)) return [];
  const out: Drawing[] = [];
  for (const d of list.slice(0, DRAWINGS_MAX)) {
    const kind = (d as Drawing)?.kind;
    const id = (d as Drawing)?.id;
    const points = (d as Drawing)?.points;
    if (typeof id !== 'string' || !TOOL_KINDS.includes(kind) || !Array.isArray(points)) continue;
    if (points.length !== POINTS[kind] || !points.every((a) => finite(a?.t) && finite(a?.p))) continue;
    const drawing: Drawing = { id, kind, points: points.map((a) => ({ t: a.t, p: a.p })) };
    if (kind === 'text') drawing.text = String((d as Drawing).text ?? '').slice(0, TEXT_MAX);
    out.push(drawing);
  }
  return out;
}

export function newId(): string {
  return Math.random().toString(36).slice(2, 10) + Date.now().toString(36);
}

// ─── Time <-> logical index ───────────────────────────────────────────────

/** The bar index a time falls at, fractional between bars; `times` are bar open times, ascending. */
export function timeToLogical(times: readonly number[], t: number, stepMs: number): number {
  const n = times.length;
  if (n === 0) return NaN;
  if (t <= times[0]) return (t - times[0]) / stepMs;
  if (t >= times[n - 1]) return n - 1 + (t - times[n - 1]) / stepMs;
  let lo = 0;
  let hi = n - 1;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (times[mid] <= t) lo = mid;
    else hi = mid;
  }
  return lo + (t - times[lo]) / (times[hi] - times[lo]);
}

/** The inverse of {@link timeToLogical}. */
export function logicalToTime(times: readonly number[], logical: number, stepMs: number): number {
  const n = times.length;
  if (n === 0) return NaN;
  if (logical <= 0) return times[0] + logical * stepMs;
  if (logical >= n - 1) return times[n - 1] + (logical - (n - 1)) * stepMs;
  const i = Math.floor(logical);
  return times[i] + (logical - i) * (times[i + 1] - times[i]);
}

/** Magnet: the nearest bar's open time and whichever of its open, high, low or close is closest to `p`. */
export function snap(candles: readonly Candle[], logical: number, p: number): Anchor | null {
  if (candles.length === 0) return null;
  const c = candles[Math.min(candles.length - 1, Math.max(0, Math.round(logical)))];
  const prices = [c.o, c.h, c.l, c.c].map(Number);
  let best = prices[0];
  for (const x of prices) if (Math.abs(x - p) < Math.abs(best - p)) best = x;
  return { t: c.t, p: best };
}

/** Fibonacci level price: level 0 at the second anchor, level 1 at the first (TradingView's convention). */
export function fibPrice(d: Drawing, level: number): number {
  const [a, b] = d.points;
  return b.p + (a.p - b.p) * level;
}

// ─── Hit testing (CSS pixels) ─────────────────────────────────────────────

export interface Pt {
  x: number;
  y: number;
}

/** A drawing projected to the screen: one point per anchor (null when off the price scale). */
export interface Projected {
  drawing: Drawing;
  pts: Pt[];
  /** Fib only: the y of each level. */
  levels?: number[];
}

export type Hit = { id: string; handle: number | null };

function distToSegment(p: Pt, a: Pt, b: Pt, ray = false): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len = dx * dx + dy * dy;
  let u = len === 0 ? 0 : ((p.x - a.x) * dx + (p.y - a.y) * dy) / len;
  u = ray ? Math.max(0, u) : Math.min(1, Math.max(0, u));
  return Math.hypot(p.x - (a.x + u * dx), p.y - (a.y + u * dy));
}

/** Approximate box of a text note (12px type) for hit testing. */
export function textBox(at: Pt, text: string): { x: number; y: number; w: number; h: number } {
  return { x: at.x, y: at.y - 16, w: Math.max(24, text.length * 7) + 8, h: 20 };
}

/**
 * The topmost drawing under `p` within `tol` px (the last drawn wins), and which handle when `handles` lists the
 * selected drawing's id and `p` is on one of its anchors.
 */
export function hitTest(items: readonly Projected[], p: Pt, tol: number, selected: string | null): Hit | null {
  const sel = selected ? items.find((i) => i.drawing.id === selected) : undefined;
  if (sel) {
    const h = sel.pts.findIndex((q) => Math.hypot(q.x - p.x, q.y - p.y) <= tol);
    if (h >= 0) return { id: sel.drawing.id, handle: h };
  }
  for (let i = items.length - 1; i >= 0; i--) {
    const { drawing: d, pts, levels } = items[i];
    const [a, b] = pts;
    let hit = false;
    switch (d.kind) {
      case 'trend':
        hit = distToSegment(p, a, b) <= tol;
        break;
      case 'ray':
        hit = distToSegment(p, a, b, true) <= tol;
        break;
      case 'hline':
        hit = Math.abs(p.y - a.y) <= tol;
        break;
      case 'rect': {
        const [x0, x1] = [Math.min(a.x, b.x), Math.max(a.x, b.x)];
        const [y0, y1] = [Math.min(a.y, b.y), Math.max(a.y, b.y)];
        hit = p.x >= x0 - tol && p.x <= x1 + tol && p.y >= y0 - tol && p.y <= y1 + tol;
        break;
      }
      case 'fib': {
        const [x0, x1] = [Math.min(a.x, b.x), Math.max(a.x, b.x)];
        hit = p.x >= x0 - tol && p.x <= x1 + tol && (levels ?? []).some((y) => Math.abs(p.y - y) <= tol);
        break;
      }
      case 'text': {
        const r = textBox(a, d.text ?? '');
        hit = p.x >= r.x - tol && p.x <= r.x + r.w + tol && p.y >= r.y - tol && p.y <= r.y + r.h + tol;
        break;
      }
    }
    if (hit) return { id: d.id, handle: null };
  }
  return null;
}
