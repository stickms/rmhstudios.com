/**
 * The `research.watches` cron: once a day the jobs worker serves the members whose weekly watch slot has come round
 * (`runWatches` in `run.server.ts`). Daily rather than weekly, so a member left out by a closed lane or a spent run is
 * served the next day instead of a week late. One row in server/jobs/index.ts.
 */
import type { PgBoss } from 'pg-boss';
import { runWatches } from './run.server';

export const WATCHES_QUEUE = 'research.watches';
/** Daily at 15:17 UTC: mid-morning in the Americas, afternoon in Europe, off the hour. */
export const WATCHES_CRON = '17 15 * * *';

export async function registerWatchesCron(boss: PgBoss): Promise<void> {
  // One run at a time and no retries: `sendOnce` already makes a repeat harmless, and a failed run is tomorrow's run.
  await boss.createQueue(WATCHES_QUEUE, { policy: 'exclusive', retryLimit: 0, expireInSeconds: 60 * 60 });
  await boss.schedule(WATCHES_QUEUE, WATCHES_CRON, {}, { tz: 'UTC' });
  await boss.work(WATCHES_QUEUE, async () => {
    await runWatches();
  });
}
