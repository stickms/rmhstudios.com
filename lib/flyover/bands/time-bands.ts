/**
 * The home feed's time bands (Sprint 16, 06): the feed's sections, derived from each row's `<time dateTime>` (the plane's
 * `meta.time`) and the reader's own zone. Pure: planes, a clock and a zone in, `Band[]` out, with no DOM and no module
 * state beyond the label table. The engine calls it on the client only, after mount, so the server never groups anything
 * and there is no hydration difference.
 *
 * A band is a run of neighbouring posts that fall in the same bucket, read down the page: a feed that is not strictly
 * newest-first (a pinned or reposted row) simply yields a second band with the same id. A plane without a time (the
 * composer, a card between posts) joins whichever band its own position falls in, because the engine assigns planes to
 * bands by `y`.
 *
 * The caught-up divider (a `station` plane, `data-fly="station"`) closes "Since your last visit": the posts above it are
 * the ones that arrived after the previous visit, so they form one band and the time buckets begin under the divider.
 */
import { dayOf } from '@/lib/calendar/tz';
import type { Band, Plane } from '../types';

export type TimeBandId = 'last-hour' | 'today' | 'yesterday' | 'this-week' | 'earlier' | 'since-last-visit';
type Bucket = Exclude<TimeBandId, 'since-last-visit'>;

const HOUR_MS = 3_600_000;

const DEFAULT_LABELS: Record<TimeBandId, string> = {
  'last-hour': 'Last hour',
  today: 'Today',
  yesterday: 'Yesterday',
  'this-week': 'This week',
  earlier: 'Earlier',
  'since-last-visit': 'Since your last visit',
};

let labels: Record<TimeBandId, string> = { ...DEFAULT_LABELS };

/**
 * The translated band names (`feed-band-<id>` keys from `components/flyover/labels-feed.ts`); a missing key keeps the
 * English default. Called by the labels loader at boot, before the first measure.
 */
export function setTimeBandLabels(source: Readonly<Record<string, string>>): void {
  const next = { ...DEFAULT_LABELS };
  for (const id of Object.keys(DEFAULT_LABELS) as TimeBandId[]) {
    const value = source[`feed-band-${id}`];
    if (typeof value === 'string' && value !== '') next[id] = value;
  }
  labels = next;
}

/** The whole days from the zone's calendar day of `earlier` to that of `later` (DST-safe: day strings, not 24 h steps). */
function dayDiff(later: number, earlier: number, zone: string): number {
  const dayNumber = (ms: number): number => {
    const [y, m, d] = dayOf(ms, zone).split('-').map(Number) as [number, number, number];
    return Date.UTC(y, m - 1, d) / 86_400_000;
  };
  return dayNumber(later) - dayNumber(earlier);
}

/** The bucket of one instant: the last hour first, then the reader's calendar day, yesterday, the last week, the rest. */
export function bucketOf(time: number, now: number, zone: string): Bucket {
  if (now - time < HOUR_MS) return 'last-hour';
  let diff: number;
  try {
    diff = dayDiff(now, time, zone);
  } catch {
    diff = dayDiff(now, time, 'UTC');
  }
  if (diff <= 0) return 'today';
  if (diff === 1) return 'yesterday';
  if (diff < 7) return 'this-week';
  return 'earlier';
}

interface Run {
  id: TimeBandId;
  start: number;
  bottom: number;
}

export function timeBands(planes: readonly Plane[], now: number, zone: string): Band[] {
  const divider = planes.find((p) => p.kind === 'station');
  const timed = planes
    .filter((p) => p.kind !== 'station' && typeof p.meta.time === 'number' && Number.isFinite(p.meta.time))
    .sort((a, b) => a.rect.y - b.rect.y);

  const runs: Run[] = [];
  for (const p of timed) {
    const id: TimeBandId =
      divider && p.rect.y < divider.rect.y ? 'since-last-visit' : bucketOf(p.meta.time as number, now, zone);
    const bottom = p.rect.y + p.rect.h;
    const last = runs[runs.length - 1];
    if (last && last.id === id) last.bottom = Math.max(last.bottom, bottom);
    else runs.push({ id, start: p.rect.y, bottom });
  }

  return runs.map((run, i) => {
    const next = runs[i + 1];
    // "Since your last visit" ends at the divider; every other band ends where the next begins, the last at its own foot.
    const end = run.id === 'since-last-visit' && divider ? divider.rect.y : next ? next.start : run.bottom;
    return { id: run.id, start: run.start, end, label: labels[run.id], tone: (i % 2) as 0 | 1 };
  });
}
