/** Positions on a PDF page. A matrix is `[a b c d e f]`, as PDF writes one: x' = ax + cy + e, y' = bx + dy + f. */
export type Matrix = readonly [number, number, number, number, number, number];
export interface Point {
  x: number;
  y: number;
}
/** Level with its page. */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const IDENTITY: Matrix = [1, 0, 0, 1, 0, 0];

/** `inner`, then `outer`. */
export const multiply = (inner: Matrix, outer: Matrix): Matrix => [
  inner[0] * outer[0] + inner[1] * outer[2],
  inner[0] * outer[1] + inner[1] * outer[3],
  inner[2] * outer[0] + inner[3] * outer[2],
  inner[2] * outer[1] + inner[3] * outer[3],
  inner[4] * outer[0] + inner[5] * outer[2] + outer[4],
  inner[4] * outer[1] + inner[5] * outer[3] + outer[5],
];

export const apply = (m: Matrix, p: Point): Point => ({ x: m[0] * p.x + m[2] * p.y + m[4], y: m[1] * p.x + m[3] * p.y + m[5] });

/** Null for a matrix that flattens everything onto a line. */
export function invert(m: Matrix): Matrix | null {
  const det = m[0] * m[3] - m[1] * m[2];
  if (!Number.isFinite(1 / det)) return null;
  return [m[3] / det, -m[1] / det, -m[2] / det, m[0] / det, (m[2] * m[5] - m[3] * m[4]) / det, (m[1] * m[4] - m[0] * m[5]) / det];
}

export function boundsOf(points: readonly Point[]): Rect {
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  const [x, y] = [Math.min(...xs), Math.min(...ys)];
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y };
}

/** A rectangle's corners, in order around it, turned by `angle` (clockwise where y points down) about its middle. */
export function cornersOf(rect: Rect, angle = 0): Point[] {
  const cx = rect.x + rect.width / 2;
  const cy = rect.y + rect.height / 2;
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  return ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([i, j]) => {
    const [dx, dy] = [(i * rect.width) / 2, (j * rect.height) / 2];
    return { x: cx + dx * cos - dy * sin, y: cy + dx * sin + dy * cos };
  });
}

const side = (p: Point, a: Point, b: Point) => (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);

/** Whether `p` is in the four-cornered shape `quad`, whose corners go round it either way. */
export function inside(p: Point, quad: readonly Point[]): boolean {
  let sign = 0;
  for (let i = 0; i < quad.length; i++) {
    const s = Math.sign(side(p, quad[i]!, quad[(i + 1) % quad.length]!));
    if (s !== 0 && sign !== 0 && s !== sign) return false;
    if (s !== 0) sign = s;
  }
  return true;
}

/** Whether two convex shapes share any ground: no side of either has the other wholly beyond it. */
export function overlap(a: readonly Point[], b: readonly Point[]): boolean {
  for (const [one, other] of [[a, b], [b, a]] as const) {
    for (let i = 0; i < one.length; i++) {
      const p = one[i]!;
      const q = one[(i + 1) % one.length]!;
      const axis = { x: q.y - p.y, y: p.x - q.x };
      const on = (shape: readonly Point[]) => shape.map((c) => c.x * axis.x + c.y * axis.y);
      const [m, n] = [on(one), on(other)];
      if (Math.max(...m) <= Math.min(...n) || Math.max(...n) <= Math.min(...m)) return false;
    }
  }
  return true;
}
