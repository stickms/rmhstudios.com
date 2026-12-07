/** Drawing mode's brush: obamify's `draw` (src/app.rs) on the page-side state. Pure; no DOM. */
import {
  DRAW_ALPHA,
  DRAW_BLANK,
  DRAW_BRUSH_BLACK,
  DRAW_BRUSH_COLOR,
  DRAW_BRUSH_FEATHER,
  DRAW_FORCE_BASE,
  DRAW_FORCE_PER_STROKE,
  DRAW_SIDE,
} from './constants';
import type { DrawState } from './types';

const CELLS = DRAW_SIDE * DRAW_SIDE;

export function createDrawState(): DrawState {
  const colors = new Float32Array(CELLS * 3);
  const r = ((DRAW_BLANK >> 16) & 255) / 255;
  const g = ((DRAW_BLANK >> 8) & 255) / 255;
  const b = (DRAW_BLANK & 255) / 255;
  for (let i = 0; i < CELLS; i++) {
    colors[i * 3] = r;
    colors[i * 3 + 1] = g;
    colors[i * 3 + 2] = b;
  }
  return { colors, strokeIds: new Uint32Array(CELLS), strokeCount: 0 };
}

/** obamify's point_to_line_dist. */
function distToSegment(px: number, py: number, x0: number, y0: number, x1: number, y1: number): number {
  const dx = x1 - x0;
  const dy = y1 - y0;
  if (dx === 0 && dy === 0) return Math.hypot(px - x0, py - y0);
  const t = ((px - x0) * dx + (py - y0) * dy) / (dx * dx + dy * dy);
  if (t < 0) return Math.hypot(px - x0, py - y0);
  if (t > 1) return Math.hypot(px - x1, py - y1);
  return Math.hypot(px - (x0 + t * dx), py - (y0 + t * dy));
}

/** Blend every cell near the segment toward `color` and stamp it with `strokeId`; returns the cells touched. */
export function brushSegment(
  state: DrawState,
  positions: Float32Array,
  from: { x: number; y: number } | null,
  to: { x: number; y: number },
  color: number,
  strokeId: number,
): number[] {
  const reach = color === 0x000000 ? DRAW_BRUSH_BLACK : DRAW_BRUSH_COLOR;
  const limit = reach + DRAW_BRUSH_FEATHER;
  const fx = from ? from.x : to.x;
  const fy = from ? from.y : to.y;
  const cr = ((color >> 16) & 255) / 255;
  const cg = ((color >> 8) & 255) / 255;
  const cb = (color & 255) / 255;
  const { colors, strokeIds } = state;
  const touched: number[] = [];
  for (let i = 0; i < CELLS; i++) {
    const dist = distToSegment(positions[i * 2]!, positions[i * 2 + 1]!, fx, fy, to.x, to.y);
    if (!(dist < limit)) continue;
    const a = Math.min(Math.max((limit - dist) / DRAW_BRUSH_FEATHER, 0), 1) * DRAW_ALPHA;
    const o = i * 3;
    colors[o] = (1 - a) * colors[o]! + a * cr;
    colors[o + 1] = (1 - a) * colors[o + 1]! + a * cg;
    colors[o + 2] = (1 - a) * colors[o + 2]! + a * cb;
    strokeIds[i] = strokeId;
    touched.push(i);
  }
  return touched;
}

export function strokeForce(strokeId: number): number {
  return DRAW_FORCE_BASE + Math.sqrt(strokeId * DRAW_FORCE_PER_STROKE);
}

function toByte(c: number): number {
  const v = Math.floor(c * 256);
  return v < 0 ? 0 : v > 255 ? 255 : v;
}

export function drawColorsRgb(state: DrawState): Uint8Array {
  const { colors } = state;
  const out = new Uint8Array(colors.length);
  for (let i = 0; i < colors.length; i++) out[i] = toByte(colors[i]!);
  return out;
}

export function drawColorsRgba(state: DrawState): Uint8Array {
  const { colors } = state;
  const out = new Uint8Array(CELLS * 4);
  for (let i = 0, s = 0, d = 0; i < CELLS; i++, s += 3, d += 4) {
    out[d] = toByte(colors[s]!);
    out[d + 1] = toByte(colors[s + 1]!);
    out[d + 2] = toByte(colors[s + 2]!);
    out[d + 3] = 255;
  }
  return out;
}
