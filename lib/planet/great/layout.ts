/**
 * THE GREAT TREE, in numbers (docs/design/navigation.md, "The whole site on it"): the globe as large as the window, a round
 * ball a little wider than it. The core is in the middle, the places stand left and right of the trunk, row by row in the
 * column's order, as large as their row allows, and what lies under a place is one line of small names below it, each at the
 * end of a bough of its limb. The account and what else belongs to nobody's place stand on the roots.
 *
 * As in ../globe/tree.ts all of it is in shares, here of the ball's radius, from its middle.
 */
import { clamp } from '@/lib/core/math';
import { MOST, WILD, along, limbTo, type Limb, type Point } from '../globe/tree';

const { abs, ceil, floor, max, min, sin, sqrt, PI } = Math;
export const HEART: Point = [0, 0];

/** A name on it: its middle, its type and how wide it is, in shares; and its light. */
export interface Mark {
  at: Point;
  size: number;
  wide: number;
  knot: Point;
}
/** A small name: which place it belongs to, and which of that place's it is. */
export interface Twig extends Mark {
  of: number;
  nth: number;
}
export interface Great {
  /** The ball's radius, px. */
  r: number;
  places: Mark[];
  twigs: Twig[];
  roots: Mark[];
  /** One for every limb the light has (../globe/shaders.ts), the roots' and the wild ones' last; none where it has no use. */
  limbs: (Limb | undefined)[];
  /** Of each small name its limb, where its bough leaves that, and where it ends. */
  boughs: Float32Array;
  /** How high a small name's row is: what a hand can press. */
  band: number;
  /** The line of small names under each place, from its first word to its last: where the light dims itself. */
  lines: ({ at: Point; wide: number } | undefined)[];
}

/** The ball for a window: round, a little wider than it, and never lower than a window that stands on end. */
export const radius = (w: number, h: number): number => max(0.51 * w, 0.54 * h);
/** The first of the roots' limbs: they have those the wild ones have elsewhere. */
export const ROOT = MOST;
/** The room a small name has besides its word, in its own type: its light before it and the gap after. */
const [LIGHT, GAP] = [1.08, 1];

/**
 * `words` is how wide each place's name is, in ems, `under` the same of what lies under it and `roots` of the names at the
 * foot. `coarse`: a finger points here.
 */
export function great(
  { w, h, coarse = false }: { w: number; h: number; coarse?: boolean },
  words: readonly number[],
  under: readonly (readonly number[])[],
  roots: readonly number[],
  here: number | null,
): Great {
  const r = radius(w, h);
  const [half, high] = [w / 2 / r, h / 2 / r];
  /** How far out a name may reach so far up or down. */
  const edge = (y: number) => min(half - 14 / r, 0.97 * sqrt(max(0, 1 - y * y)));
  const rows = max(1, ceil(words.length / 2));
  const foot = high - max(coarse ? 74 : 62, h * 0.075) / r;
  const top = -high + max(10, h * 0.014) / r;
  const step = (foot - top) / rows;
  const small = clamp(h * 0.0185, 15, 21) / r;
  // Where a finger is to press it, a small name has as much of its row as there is, up to 44px.
  const band = min(coarse ? 44 / r : small * 1.7, step * 0.46);
  const has = band > small * 1.3;
  const places: Mark[] = [];
  const twigs: Twig[] = [];
  const limbs: (Limb | undefined)[] = Array.from({ length: MOST + WILD }, () => undefined);
  const boughs: number[] = [];
  const lines: Great['lines'] = [];
  words.forEach((word, i) => {
    const side = i % 2 ? 1 : -1;
    const row = floor(i / 2);
    const bold = i === here ? 1.1 : 1;
    const y = top + step * (row + (has ? 0.36 : 0.5));
    const reach = edge(abs(y) + step * 0.2);
    // They stand further out in the middle, and every other one a little more: a crown, and not a list.
    const wish = 0.19 + 0.12 * sin(((row + 0.5) / rows) * PI) + (row % 2 ? 0.075 : 0);
    const size = min(
      step * (has ? 0.56 : 0.66),
      0.096 * half * (i === here ? 1.06 : 1),
      (reach - 0.17) / (word * bold),
    );
    const wide = word * bold * size;
    const x = max(0.17, min(wish, reach - wide));
    const knot: Point = [side * (x - 0.3 * size - 0.015), y + 0.03 * size];
    places.push({ at: [side * (x + wide / 2), y], size, wide, knot });
    limbs[i] = limbTo(HEART, knot, i, 0.05, 0.42, 0.18);
    if (!has) return;
    const line = top + step * (row + 1) - band / 2 - (step - band - size) * 0.12;
    const end = edge(abs(line) + small * 0.5);
    let from = x + size * 0.12;
    (under[i] ?? []).forEach((wide, nth) => {
      const out = from + (LIGHT + wide) * small;
      if (out > end) return;
      const dot: Point = [side * (from + small * 0.3), line];
      twigs.push({
        ...{ of: i, nth, size: small, wide: wide * small, knot: dot },
        at: [side * (from + (LIGHT + wide / 2) * small), line],
      });
      boughs.push(i, 0.55 + 0.05 * min(nth, 5), ...dot);
      from = out + GAP * small;
      const first = x + size * 0.12 + LIGHT * small;
      lines[i] = { at: [(side * (first + out)) / 2, line], wide: out - first };
    });
  });
  const base = clamp(h * 0.022, 16, 24) / r;
  const gap = base * 1.9;
  const whole = roots.reduce((sum, word) => sum + word * base + gap, -gap);
  const by = min(1, (1.8 * edge(high - base)) / whole);
  let from = (-whole * by) / 2;
  const feet = roots.map((word, i): Mark => {
    const wide = word * base * by;
    const x = from + wide / 2;
    from += wide + gap * by;
    const y = high - max(coarse ? 24 : 0, 1.05 * base * r + 4) / r;
    const knot: Point = [x, y - base * 1.15];
    limbs[ROOT + i] = limbTo(HEART, knot, i, 0.08, 0.5, 0.4);
    return { at: [x, y], size: base * by, wide, knot };
  });
  // The wild ones go up out of the window.
  [-0.24, 0.2, 0.03].forEach((x, i) => {
    limbs[ROOT + 4 + i] = limbTo(HEART, [x, -min(0.95, high * 1.12)], i, 0.1, 0.7, 0.1);
  });
  return {
    r,
    places,
    twigs,
    roots: feet,
    limbs,
    boughs: new Float32Array(boughs),
    band,
    lines,
  };
}

/** Whether a point is on a limb, and how far from it, in shares: what the pointer is on where no name is. */
export function near([x, y]: Point, limb: Limb): number {
  let best = 9;
  // From where it has left the trunk: there all are one.
  for (let i = 0; i <= 16; i++) {
    const { p } = along(HEART, limb, 0.36 + 0.04 * i);
    best = min(best, (p[0] - x) ** 2 + (p[1] - y) ** 2);
  }
  return sqrt(best);
}

/** How a bough runs: down from its limb, along under the names before its own, and up to its light. As the shader has it. */
export function bough(limb: Limb, from: number, [x, y]: Point): Point[] {
  const { p } = along(HEART, limb, from);
  const [ax, ay, bx, by] = [p[0] + (x - p[0]) * 0.1, y + 0.042, x - (x - p[0]) * 0.16, y + 0.042];
  return [0, 0.2, 0.4, 0.6, 0.8, 1].map((t) => {
    const u = 1 - t;
    const curve = (a: number, b: number, c: number, d: number) =>
      u * u * u * a + 3 * u * u * t * b + 3 * u * t * t * c + t * t * t * d;
    return [curve(p[0], ax, bx, x), curve(p[1], ay, by, y)];
  });
}
