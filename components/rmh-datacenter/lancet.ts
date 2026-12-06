/**
 * The lancet-arch clip for the kit's ClipReveal: a section opens as a pointed window that grows up out of its sill
 * until the arch is wide and tall enough to leave the whole box showing. Both ends are the same polygon (thirteen
 * points), scaled about the middle of the sill, which ClipReveal needs to interpolate. Symmetric, so no RTL variant.
 */
import type { ClipShape } from '@/components/venture-fx';

/** One pointed arch in a unit box: sill corners, springing at 45% from the top, apex at the top. */
const ARCH: readonly [number, number][] = [
  [0, 1],
  [0, 0.45],
  [0.04, 0.3],
  [0.12, 0.17],
  [0.24, 0.07],
  [0.37, 0.02],
  [0.5, 0],
  [0.63, 0.02],
  [0.76, 0.07],
  [0.88, 0.17],
  [0.96, 0.3],
  [1, 0.45],
  [1, 1],
];

/** The arch scaled by `k` about the middle of the sill, as a CSS polygon. */
export function lancetPolygon(k: number): string {
  const pt = ([x, y]: readonly [number, number]) =>
    `${(50 + (x - 0.5) * 100 * k).toFixed(2)}% ${(100 - (1 - y) * 100 * k).toFixed(2)}%`;
  return `polygon(${ARCH.map(pt).join(', ')})`;
}

/** Closed: a sliver at the sill. Open: big enough that the box sits wholly inside the arch. */
export const LANCET: ClipShape = { from: lancetPolygon(0.04), to: lancetPolygon(2.3) };
