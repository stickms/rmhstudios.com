/**
 * Rebar & Rutabaga, the rooms page's hand-inked plan (the maximalist redesign, "Rooms"). The plan's rectangles in
 * `plan.ts` are data; the page draws them as an architect's freehand sketch: each side a wobbling stroke that runs a
 * little past the corner, each chair a lump, each flame and bulb a spiky splat. Pure and deterministic (seeded), so
 * the server and the client draw the same strokes; pass a changing `t` to make the ink boil.
 */
import { rng, wobbleLine } from './organic';
import type { Rect } from './plan';

const r2 = (n: number) => Math.round(n * 100) / 100;

/**
 * A rectangle as four freehand strokes, each running `over` past its corners (in the rectangle's units). `amp` is how
 * far a stroke wanders sideways.
 */
export function inkRect(r: Rect, seed: number, { t = 0, amp = 0.09, over = 0.2, step = 0.35 }: { t?: number; amp?: number; over?: number; step?: number } = {}): string {
  const { x, y, w, h } = r;
  const sides: [number, number, number, number][] = [
    [x - over, y, x + w + over * 0.6, y],
    [x + w, y - over * 0.7, x + w, y + h + over],
    [x + w + over * 0.4, y + h, x - over, y + h],
    [x, y + h + over * 0.5, x, y - over],
  ];
  return sides.map(([x1, y1, x2, y2], i) => wobbleLine({ seed: seed + i * 13, x1, y1, x2, y2, amp, step, t })).join('');
}

/** A single freehand stroke between two points (units of the drawing). */
export function inkLine(x1: number, y1: number, x2: number, y2: number, seed: number, { t = 0, amp = 0.07, step = 0.35 }: { t?: number; amp?: number; step?: number } = {}): string {
  return wobbleLine({ seed, x1, y1, x2, y2, amp, step, t });
}

/** A spiky star splat: `arms` uneven points round an uneven core, never a disc. */
export function splat(cx: number, cy: number, r: number, seed: number, arms = 6): string {
  const rand = rng(seed);
  const n = arms * 2;
  const tilt = rand() * Math.PI;
  let d = '';
  for (let i = 0; i < n; i++) {
    const a = tilt + (i / n) * Math.PI * 2 + (rand() - 0.5) * 0.35;
    const rr = i % 2 === 0 ? r * (0.75 + rand() * 0.5) : r * (0.22 + rand() * 0.2);
    d += `${i === 0 ? 'M' : 'L'}${r2(cx + Math.cos(a) * rr)} ${r2(cy + Math.sin(a) * rr)}`;
  }
  return `${d}Z`;
}

/** A lump: an irregular polygon of `n` points whose radius wanders by a third, for a chair seen from above. */
export function lump(cx: number, cy: number, r: number, seed: number, n = 11): string {
  const rand = rng(seed);
  let d = '';
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2 + (rand() - 0.5) * 0.4;
    const rr = r * (0.7 + rand() * 0.55);
    d += `${i === 0 ? 'M' : 'L'}${r2(cx + Math.cos(a) * rr)} ${r2(cy + Math.sin(a) * rr)}`;
  }
  return `${d}Z`;
}

/** A freehand arrowhead at (x, y) pointing along `angle` radians: a ragged barb of six points. */
export function barb(x: number, y: number, angle: number, size: number, seed: number): string {
  const rand = rng(seed);
  const pts: [number, number][] = [
    [0, 0],
    [-size, -size * (0.34 + rand() * 0.08)],
    [-size * (0.72 + rand() * 0.1), -size * 0.05],
    [-size * (0.78 + rand() * 0.1), size * 0.06],
    [-size, size * (0.34 + rand() * 0.08)],
    [-size * 0.1, size * 0.02],
  ];
  const c = Math.cos(angle);
  const s = Math.sin(angle);
  return pts.map(([px, py], i) => `${i === 0 ? 'M' : 'L'}${r2(x + px * c - py * s)} ${r2(y + px * s + py * c)}`).join('') + 'Z';
}
