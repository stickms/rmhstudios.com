import { DAY_MS, MARK_KINDS, type MarkKind, type Marks } from '@/lib/wrapped/marks';

/** The paper is this many units across, 31 days of it; `RISE` is the tallest day of the year. */
export const WIDTH = 620;
export const RISE = 96;
/** How far a sheet runs on behind the next one, so none shows its foot while they stand up. */
export const DEEP = 124;
const LAST = 30;
const STEP = WIDTH / LAST;

export interface Month {
  /** 0 is January. */
  month: number;
  /** The day of the year its first day is. */
  first: number;
  /** What happened on each of its days. */
  days: number[];
  total: number;
  kinds: Record<MarkKind, number>;
}

/** The year cut into its twelve months. */
export function monthsOf(year: number, marks: Marks): Month[] {
  const zero = Date.UTC(year, 0, 1);
  const months: Month[] = Array.from({ length: 12 }, (_, month) => {
    const first = (Date.UTC(year, month, 1) - zero) / DAY_MS;
    const days = Array.from({ length: (Date.UTC(year, month + 1, 1) - zero) / DAY_MS - first }, () => 0);
    return { month, first, days, total: 0, kinds: Object.fromEntries(MARK_KINDS.map((k) => [k, 0])) as Month['kinds'] };
  });
  for (const kind of MARK_KINDS) {
    for (const [day, count] of marks[kind]) {
      const m = months.findLast((it) => it.first <= day);
      if (!m || day - m.first >= m.days.length) continue;
      m.days[day - m.first]! += count;
      m.total += count;
      m.kinds[kind] += count;
    }
  }
  return months;
}

/** The month with the most in it, the earlier of two alike, or null in a year with nothing. */
export const busiest = (months: readonly Month[]): number | null =>
  months.reduce<number | null>((best, m) => (m.total > (best === null ? 0 : months[best]!.total) ? m.month : best), null);

const n = (v: number) => +v.toFixed(1);

/** The top edge of a month's paper: a hill at every busy day, against the busiest day of the year. */
export function ridge(days: readonly number[], most: number): string {
  // By its logarithm, so one like stays in sight of the day a post had a thousand; each day leans on its neighbours.
  const height = (i: number) => (most > 0 ? Math.log1p(days[i] ?? 0) / Math.log1p(most) : 0);
  const point = (i: number) => (height(i) * 0.74 + (height(i - 1) + height(i + 1)) * 0.13) * RISE;
  // Each day's slope is the one between its neighbours, so the edge runs on through a day instead of resting on it.
  const slope = (i: number) => (i === 0 || i === LAST ? 0 : (point(i + 1) - point(i - 1)) / 6);
  let d = `M0 ${n(RISE - point(0))}`;
  for (let i = 0; i < LAST; i++) {
    const [a, b] = [RISE - point(i) - slope(i), RISE - point(i + 1) + slope(i + 1)];
    d += `C${n((i + 1 / 3) * STEP)} ${n(a)} ${n((i + 2 / 3) * STEP)} ${n(b)} ${n((i + 1) * STEP)} ${n(RISE - point(i + 1))}`;
  }
  return d;
}

/** The day of the month under a point across the paper, 0 to 1. */
export const dayAt = (across: number, days: number): number =>
  Math.min(days - 1, Math.max(0, Math.round((across * WIDTH) / STEP)));
