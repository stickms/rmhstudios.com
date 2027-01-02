/** Deletes what the privacy page says is deleted, once a day, in the `jobs` worker. */
import { prunePlayStats } from './play.server';
import { pruneReportGroups } from './reports.server';

export const GAME_REPORTS_PRUNE_QUEUE = 'game-reports.prune';
const GAME_REPORTS_PRUNE_CRON = '20 4 * * *';

export async function runGameReportsPrune(): Promise<void> {
  const groups = await pruneReportGroups();
  const playRows = await prunePlayStats();
  console.warn(`[game-reports] pruned groups=${groups} playRows=${playRows}`);
}

export async function registerGameReportsPrune(boss: {
  createQueue: (name: string, options?: object) => Promise<unknown>;
  schedule: (name: string, cron: string, data: object, options: object) => Promise<unknown>;
  work: (name: string, handler: () => Promise<void>) => Promise<unknown>;
}): Promise<void> {
  await boss.createQueue(GAME_REPORTS_PRUNE_QUEUE);
  await boss.schedule(GAME_REPORTS_PRUNE_QUEUE, GAME_REPORTS_PRUNE_CRON, {}, { tz: 'UTC' });
  await boss.work(GAME_REPORTS_PRUNE_QUEUE, runGameReportsPrune);
}
