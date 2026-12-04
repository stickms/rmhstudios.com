/**
 * Month bands (Sprint 16, 24): the question-of-the-day archive grouped by calendar month ("November 2026"), derived from
 * each row's `<time dateTime>` (the plane's `meta.time`). Pure: planes in, `Band[]` out, no DOM. A question's day is a
 * calendar day, not an instant, so months are read in UTC for every reader (the archive's `dateTime` is the bare day,
 * which parses as UTC midnight); the name of the month is formatted in the reader's language after mount.
 *
 * A band is a run of neighbouring rows in the same month, read down the page; a plane without a time joins whichever band
 * its own position falls in (the engine assigns planes to bands by `y`).
 */
import { currentDocumentLocale, formatDate } from '@/lib/core/format';
import type { Band, Plane } from '../types';

let fallbackLabel = 'Month';

/** The label used when the date formatter fails (`inbox-band-month` from `components/flyover/labels-inbox.ts`). */
export function setMonthBandFallback(source: Readonly<Record<string, string>>): void {
  const value = source['inbox-band-month'];
  fallbackLabel = typeof value === 'string' && value !== '' ? value : 'Month';
}

/** "November 2026" in the page's language. */
export function monthLabel(time: number, locale: string = currentDocumentLocale()): string {
  try {
    return formatDate(time, locale, { month: 'long', year: 'numeric', timeZone: 'UTC' });
  } catch {
    return fallbackLabel;
  }
}

/** The month's id: `YYYY-MM`, UTC. */
export function monthKey(time: number): string {
  const d = new Date(time);
  return `${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, '0')}`;
}

interface Run {
  key: string;
  time: number;
  start: number;
  bottom: number;
}

export function monthBands(planes: readonly Plane[]): Band[] {
  const timed = planes
    .filter((p) => typeof p.meta.time === 'number' && Number.isFinite(p.meta.time))
    .sort((a, b) => a.rect.y - b.rect.y);

  const runs: Run[] = [];
  for (const p of timed) {
    const time = p.meta.time as number;
    const key = monthKey(time);
    const bottom = p.rect.y + p.rect.h;
    const last = runs[runs.length - 1];
    if (last && last.key === key) last.bottom = Math.max(last.bottom, bottom);
    else runs.push({ key, time, start: p.rect.y, bottom });
  }

  return runs.map((run, i) => {
    const next = runs[i + 1];
    return {
      id: `month-${run.key}`,
      start: run.start,
      end: next ? next.start : run.bottom,
      label: monthLabel(run.time),
      tone: (i % 2) as 0 | 1,
    };
  });
}
