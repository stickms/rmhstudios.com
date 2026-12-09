/**
 * Notifications grouped by day (Meniscus, inbox pattern): the rows fall under quiet 15/600 heads, "Today", "Yesterday",
 * then the date. Pure, so the boundaries are tested in any zone: a day is the reader's local calendar day.
 */
export type DayBucket = 'today' | 'yesterday' | 'earlier';

export interface DaySection<T> {
  /** The local calendar day, `YYYY-M-D`, stable for React keys. */
  key: string;
  bucket: DayBucket;
  /** Any instant in that day (the first row's), for formatting an `earlier` head. */
  at: Date;
  items: T[];
}

const dayKey = (d: Date) => `${d.getFullYear()}-${d.getMonth() + 1}-${d.getDate()}`;

/** Splits rows (newest first, as the inbox lists them) into one section per local day, in the same order. */
export function groupByDay<T>(items: readonly T[], at: (item: T) => Date, now: Date = new Date()): DaySection<T>[] {
  const today = dayKey(now);
  const y = new Date(now);
  y.setDate(y.getDate() - 1);
  const yesterday = dayKey(y);
  const out: DaySection<T>[] = [];
  for (const item of items) {
    const when = at(item);
    const key = dayKey(when);
    const last = out[out.length - 1];
    if (last && last.key === key) {
      last.items.push(item);
      continue;
    }
    out.push({
      key,
      bucket: key === today ? 'today' : key === yesterday ? 'yesterday' : 'earlier',
      at: when,
      items: [item],
    });
  }
  return out;
}
