/** The jobs ledger's pure half (/rmhladder/jobs). Client-safe. */

const DAY = 86_400_000;

/** The UTC Monday that starts the week holding `date`, at 00:00. */
export function weekStart(date: Date): Date {
  const d = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate()));
  const back = (d.getUTCDay() + 6) % 7;
  return new Date(d.getTime() - back * DAY);
}

export interface ArrivalWeek {
  /** The week's Monday, as a time. */
  start: number;
  count: number;
}

/**
 * Postings found per week over the last `weeks` weeks, oldest first, counted from the dates of the rows the reader has
 * loaded. A row with no usable date is left out; a row older than the window is too.
 */
export function arrivalWeeks(dates: Array<Date | string | null | undefined>, now: Date, weeks = 12): ArrivalWeek[] {
  const last = weekStart(now).getTime();
  const out: ArrivalWeek[] = Array.from({ length: weeks }, (_, i) => ({ start: last - (weeks - 1 - i) * 7 * DAY, count: 0 }));
  for (const raw of dates) {
    if (!raw) continue;
    const d = new Date(raw);
    if (Number.isNaN(d.getTime())) continue;
    const idx = Math.round((weekStart(d).getTime() - out[0]!.start) / (7 * DAY));
    if (idx >= 0 && idx < weeks) out[idx]!.count += 1;
  }
  return out;
}

/** Whether `date` falls in the week that starts at `start`. */
export function inWeek(date: Date | string | null | undefined, start: number): boolean {
  if (!date) return false;
  const d = new Date(date);
  return !Number.isNaN(d.getTime()) && weekStart(d).getTime() === start;
}

/** A 0 to 100 confidence as filled segments of ten. */
export function evidenceTens(confidence: number | null | undefined): number {
  const c = Math.max(0, Math.min(100, Math.round(confidence ?? 0)));
  return Math.round(c / 10);
}

/** Whole days from `now` to `date`, rounded up; negative once it has passed. */
export function daysUntil(date: Date | string, now: Date): number {
  return Math.ceil((new Date(date).getTime() - now.getTime()) / DAY);
}
