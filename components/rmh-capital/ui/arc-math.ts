/**
 * The company arc: one line that rises through the stations (the six businesses in stage order), drawn one segment
 * per panel in a 0..100 viewBox that is stretched to the panel (`preserveAspectRatio="none"`, so the stroke is
 * `vector-effect: non-scaling-stroke`). y runs downward, as in SVG: the arc starts low and ends high.
 *
 * The rise eases out (a quarter sine): steep at the first cheque, flattening toward the last sale. Each segment is
 * a cubic Bezier with the curve's own tangents at both ends, so consecutive panels of equal width join smoothly.
 */

/** The arc's lowest and highest points in the viewBox. */
export const ARC_LOW = 86;
export const ARC_HIGH = 14;

/** y at station `t` (0 = the first station; `count` = the end of the last segment). */
export function arcY(t: number, count: number): number {
  const u = Math.min(1, Math.max(0, t / count));
  return ARC_LOW - (ARC_LOW - ARC_HIGH) * Math.sin((u * Math.PI) / 2);
}

/** dy/dt at station `t`. */
export function arcSlope(t: number, count: number): number {
  const u = Math.min(1, Math.max(0, t / count));
  return -(ARC_LOW - ARC_HIGH) * (Math.PI / (2 * count)) * Math.cos((u * Math.PI) / 2);
}

const r = (n: number) => Math.round(n * 100) / 100;

/** The path for station `index`'s panel: from its station at x=0 to the next at x=100. */
export function arcSegment(index: number, count: number): string {
  const y0 = arcY(index, count);
  const y3 = arcY(index + 1, count);
  // One station step spans 100 viewBox units, so a Bezier handle a third of the way carries a third of the slope.
  const y1 = y0 + arcSlope(index, count) / 3;
  const y2 = y3 - arcSlope(index + 1, count) / 3;
  return `M0 ${r(y0)}C${r(100 / 3)} ${r(y1)} ${r(200 / 3)} ${r(y2)} 100 ${r(y3)}`;
}

/** The colour-shifting ink's two ends: emerald at the first station, cobalt at the last. */
export const ARC_FROM = '#0a6b4a';
export const ARC_TO = '#1b3fd6';

function mixHex(a: string, b: string, f: number): string {
  const pa = [1, 3, 5].map((i) => parseInt(a.slice(i, i + 2), 16));
  const pb = [1, 3, 5].map((i) => parseInt(b.slice(i, i + 2), 16));
  return `#${pa
    .map((c, i) => Math.round(c + (pb[i]! - c) * f))
    .map((c) => c.toString(16).padStart(2, '0'))
    .join('')}`;
}

/** The ink at station `index` of `count` (0 to count), mixed from emerald to cobalt. */
export function arcColor(index: number, count: number, from = ARC_FROM, to = ARC_TO): string {
  return mixHex(from, to, count > 0 ? Math.min(1, Math.max(0, index / count)) : 0);
}
