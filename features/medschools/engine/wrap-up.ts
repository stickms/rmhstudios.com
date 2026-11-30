/**
 * When a school wraps up its interviews, from earlier cycles (pure, client-safe). Each finished cycle's running total
 * is turned into the share of ITS OWN total reached by each date (0 to 100), on the History overlay's calendar, so
 * cycles of different sizes lay over one another: the question is "when", not "how many".
 */

/** A cycle with fewer reported events than this says nothing about timing. */
export const WRAP_UP_MIN_TOTAL = 10;
/** The shares the summary line names: half the invites out, and nearly all of them. */
export const WRAP_UP_SHARES = [50, 90] as const;
/** At most this many earlier cycles are drawn (the History overlay's four, less the cycle in progress). */
export const WRAP_UP_MAX_CYCLES = 4;

export interface CalendarPoint {
  x: number;
  y: number;
}

/** `points` (a running total on the calendar) as the share of `total` reached, 0 to 100, never past 100. */
export function sharePoints(points: readonly CalendarPoint[], total: number): CalendarPoint[] {
  if (!(total > 0)) return [];
  return points.map((p) => ({ x: p.x, y: Math.min(100, Math.max(0, (p.y / total) * 100)) }));
}

/** The first calendar position at which the share reaches `share` (a step line: the day that report landed), or null. */
export function crossingX(points: readonly CalendarPoint[], share: number): number | null {
  for (const p of points) if (p.y >= share) return p.x;
  return null;
}

/**
 * The typical position at which earlier cycles reached `share`: the mean of each cycle's own crossing, rounded to a
 * day. Null with no cycle that got there.
 */
export function typicalCrossing(cycles: readonly (readonly CalendarPoint[])[], share: number): number | null {
  const xs = cycles.flatMap((pts) => {
    const x = crossingX(pts, share);
    return x === null ? [] : [x];
  });
  return xs.length === 0 ? null : Math.round(xs.reduce((a, b) => a + b, 0) / xs.length);
}
