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
export function inkRect(
  r: Rect,
  seed: number,
  { t = 0, amp = 0.09, over = 0.2, step = 0.35 }: { t?: number; amp?: number; over?: number; step?: number } = {},
): string {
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
export function inkLine(
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  seed: number,
  { t = 0, amp = 0.07, step = 0.35 }: { t?: number; amp?: number; step?: number } = {},
): string {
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
  return (
    pts.map(([px, py], i) => `${i === 0 ? 'M' : 'L'}${r2(x + px * c - py * s)} ${r2(y + px * s + py * c)}`).join('') +
    'Z'
  );
}

// ── outlines for the second pass's text treatments, as CSS polygon() in percentages ──

/** Walk a closed outline (percent points), subdividing each edge into `per` steps that each wander by `jit` percent. */
function walkCss(corners: readonly (readonly [number, number])[], seed: number, per = 6, jit = 1.1): string {
  const rand = rng(seed);
  const out: string[] = [];
  for (let i = 0; i < corners.length; i++) {
    const [ax, ay] = corners[i]!;
    const [bx, by] = corners[(i + 1) % corners.length]!;
    for (let k = 0; k < per; k++) {
      const f = k / per;
      const j = k === 0 ? 0.3 : 1;
      out.push(
        `${r2(ax + (bx - ax) * f + (rand() - 0.5) * jit * j)}% ${r2(ay + (by - ay) * f + (rand() - 0.5) * jit * j)}%`,
      );
    }
  }
  return `polygon(${out.join(', ')})`;
}

/** A luggage tag: a card with its leading end cut to a point (the eyelet is drawn separately). */
export const tagCss = (seed: number) =>
  walkCss(
    [
      [0, 50],
      [11, 2],
      [100, 0],
      [99, 100],
      [11, 98],
    ],
    seed,
    7,
    1.4,
  );

/** A price tag: a card with all four corners clipped, cut slightly out of true. */
export const priceCss = (seed: number) =>
  walkCss(
    [
      [6, 0],
      [94, 2],
      [100, 14],
      [99, 86],
      [93, 100],
      [5, 98],
      [0, 85],
      [1, 13],
    ],
    seed,
    5,
    1.2,
  );

/** A speech balloon: a lumpy body with a tail dropping from its lower leading edge. */
export function balloonCss(seed: number, points = 40): string {
  const rand = rng(seed);
  const out: string[] = [];
  for (let i = 0; i < points; i++) {
    const a = (i / points) * Math.PI * 2;
    // the tail: between about 115° and 125° (lower left in a y-down frame), swing out to the bottom corner
    const deg = (a * 180) / Math.PI;
    if (deg > 112 && deg < 128) {
      if (Math.abs(deg - 120) < 4.6) out.push(`${r2(4 + rand() * 3)}% ${r2(99 - rand() * 2)}%`);
      continue;
    }
    const r = 0.5 + (rand() - 0.5) * 0.07;
    out.push(`${r2(50 + Math.cos(a) * r * 100)}% ${r2(44 + Math.sin(a) * r * 88)}%`);
  }
  return `polygon(${out.join(', ')})`;
}
