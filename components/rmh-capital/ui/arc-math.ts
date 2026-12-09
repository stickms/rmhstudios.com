/**
 * The company arc: one line that rises through the stations (the six businesses in stage order), drawn one segment
 * per panel in a 0..100 viewBox that is stretched to the panel (`preserveAspectRatio="none"`, so the stroke is
 * `vector-effect: non-scaling-stroke`). y runs downward, as in SVG: the arc starts low and ends high.
 *
 * The rise eases out (a quarter sine): steep at the first check, flattening toward the final sale. Each segment is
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

/** A segment's four y values: its station, the two handles, the next station (as the path draws them, rounded). */
export function arcSegmentYs(index: number, count: number): [number, number, number, number] {
  const y0 = arcY(index, count);
  const y3 = arcY(index + 1, count);
  // One station step spans 100 viewBox units, so a Bezier handle a third of the way carries a third of the slope.
  const y1 = y0 + arcSlope(index, count) / 3;
  const y2 = y3 - arcSlope(index + 1, count) / 3;
  return [r(y0), r(y1), r(y2), r(y3)];
}

/** The path for station `index`'s panel: from its station at x=0 to the next at x=100. */
export function arcSegment(index: number, count: number): string {
  const [y0, y1, y2, y3] = arcSegmentYs(index, count);
  return `M0 ${y0}C${r(100 / 3)} ${y1} ${r(200 / 3)} ${y2} 100 ${y3}`;
}

/**
 * The height of the DRAWN line at place `t` (0 = the first station, `count` = the end of the last segment): the
 * segment's own Bezier, not the sine it approximates, so a ball placed with it sits on the stroke. The handles
 * sit a third of the way across, so x is linear in the Bezier's parameter and `t - index` is that parameter.
 */
export function arcCurveY(t: number, count: number): number {
  const u = Math.min(count, Math.max(0, t));
  const index = Math.min(count - 1, Math.floor(u));
  const f = u - index;
  const [y0, y1, y2, y3] = arcSegmentYs(index, count);
  const g = 1 - f;
  return g * g * g * y0 + 3 * g * g * f * y1 + 3 * g * f * f * y2 + f * f * f * y3;
}

/**
 * The tape positions at which the ball sits on each of the stations, from the first rest to the last one: evenly spaced.
 * A desktop screen holds three businesses, so only the chapter's first and last rests are stops; the ball still
 * passes every station in between at the same pace, and a phone (a rest per business) gets its own stops back.
 */
export function evenStops(first: number, last: number, n: number): number[] {
  return Array.from({ length: n }, (_, i) => (n > 1 ? first + ((last - first) * i) / (n - 1) : first));
}

/**
 * The ball's place on the line for a tape position: station `i` is where the tape rests for panel `i` (`stops[i]`,
 * ascending). Between two rests the place runs linearly from one station to the next, so at every rest it is exactly
 * the station, whatever the panels' own spacing. Before the first rest it waits at the first station; after the last
 * it stays at the last. Returns 0 to `stops.length - 1`.
 */
export function stationPlace(pos: number, stops: readonly number[]): number {
  const n = stops.length;
  if (n < 2 || !(pos > stops[0]!)) return 0;
  if (pos >= stops[n - 1]!) return n - 1;
  let i = 0;
  while (i < n - 2 && pos >= stops[i + 1]!) i += 1;
  const span = stops[i + 1]! - stops[i]!;
  return i + (span > 0 ? (pos - stops[i]!) / span : 0);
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
