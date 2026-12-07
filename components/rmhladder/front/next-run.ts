/**
 * The ladder reads every source twice a day, at 11:00 and 23:00 UTC (lib/rmhladder/scheduler.ts). The board counts
 * down to the next one from the reader's own clock: no server value, so it cannot go stale in a cached page.
 */
export const RUN_HOURS_UTC = [11, 23] as const;

export function nextRun(now: Date): Date {
  for (const h of RUN_HOURS_UTC) {
    const t = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate(), h);
    if (t > now.getTime()) return new Date(t);
  }
  return new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1, RUN_HOURS_UTC[0]));
}

/** "03:12": whole hours and minutes until the next run, rounded up so it never shows 00:00 before the run. */
export function countdown(now: Date): string {
  const minutes = Math.max(0, Math.ceil((nextRun(now).getTime() - now.getTime()) / 60000));
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
}
