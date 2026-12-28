import { xpForLevel } from '@/lib/xp/levels';

/** The rings are drawn in a square of this many units, the outermost one at `RADIUS`. */
export const SIZE = 320;
export const RADIUS = 148;
/** Past this level the space between two rings has no room for lines of its own. */
const FINE_LEVELS = 14;
const UNITS = [100, 200, 500, 1000];
const MOST_LINES = 64;

export interface Ring {
  /** Its place from the middle, as a share of the outermost ring. */
  at: number;
  /** The level it closes, or null for a line between two of them. */
  level: number | null;
}

/** How far from the middle an amount of XP lies when the next level is the bark: the wood inside a ring is the XP. */
export const reach = (xp: number, level: number): number => Math.sqrt(Math.max(0, xp) / xpForLevel(level + 1));

/** One ring for each level reached, and between them one line for every `unit` XP earned. */
export function ringsFor(xp: number, level: number): { unit: number | null; rings: Ring[] } {
  const rings: Ring[] = Array.from({ length: level }, (_, i) => ({ at: reach(xpForLevel(i + 1), level), level: i + 1 }));
  const unit = level > FINE_LEVELS ? null : (UNITS.find((u) => xp / u <= MOST_LINES) ?? UNITS.at(-1)!);
  if (unit) {
    for (let at = unit; at <= xp; at += unit) {
      if (!Number.isInteger(Math.sqrt(at / 100))) rings.push({ at: reach(at, level), level: null });
    }
  }
  return { unit, rings: rings.sort((a, b) => a.at - b.at) };
}

/** Wood is never quite round: one closed line, 100 units out from the middle, that every ring is a scaling of. */
export const RING_PATH = (() => {
  const POINTS = 28;
  const at = (i: number): [number, number] => {
    const a = (i / POINTS) * Math.PI * 2 - Math.PI / 2;
    const r = 100 + 2.1 * Math.sin(2 * a + 0.6) + 1.5 * Math.sin(3 * a + 2.2) + 0.8 * Math.sin(5 * a + 4) + 0.4 * Math.sin(9 * a);
    return [r * Math.cos(a), r * Math.sin(a)];
  };
  const n = (v: number) => +v.toFixed(2);
  let d = `M${at(0).map(n).join(' ')}`;
  for (let i = 0; i < POINTS; i++) {
    const [p0, p1, p2, p3] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    const c = (axis: 0 | 1) => [n(p1[axis] + (p2[axis] - p0[axis]) / 6), n(p2[axis] - (p3[axis] - p1[axis]) / 6)];
    const [x, y] = [c(0), c(1)];
    d += `C${x[0]} ${y[0]} ${x[1]} ${y[1]} ${n(p2[0])} ${n(p2[1])}`;
  }
  return `${d}Z`;
})();

/** Where a ring sits. The heart of a tree is off its middle, and each ring turns a little from the last. */
export function placeRing(at: number): string {
  const n = (v: number) => +v.toFixed(3);
  const off = 1 - at;
  return `translate(${n(SIZE / 2 - 15 * off)} ${n(SIZE / 2 + 9 * off)}) rotate(${n(24 * (at - 1))}) scale(${n((RADIUS / 100) * at)})`;
}

/** The level whose wood lies `distance` (0 to 1) from the middle. */
export const levelAt = (distance: number, level: number): number =>
  Math.min(level, Math.floor(Math.max(0, distance) * (level + 1)));
