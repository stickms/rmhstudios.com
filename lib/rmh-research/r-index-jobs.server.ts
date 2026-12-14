/**
 * The `research.r-index` queue: one job per researcher whose r-index a reader asked for. The web tier sends
 * (`enqueueRIndex`), the jobs worker measures (`registerRIndexWorker`, one row in server/jobs/index.ts). One run at a
 * time per worker, so the site never asks OpenAlex for more than about four requests a second.
 */
import type { PgBoss } from 'pg-boss';
import { getBoss } from '@/lib/jobs/boss.server';
import { RUN_EXPIRE_MS, runRIndex } from '@/lib/rmh-research/scholar/r-index-store.server';

export const R_INDEX_QUEUE = 'research.r-index';

interface RIndexJob {
  authorId: string;
  year: number;
}

/**
 * Queue a measurement, now or (`startAfter`) once the OpenAlex day has reset. Resolves false when there is no queue
 * (no database worker), so the caller runs it inline.
 */
export async function enqueueRIndex(authorId: string, year: number, opts: { startAfter?: Date | undefined } = {}): Promise<boolean> {
  try {
    const boss = await getBoss();
    if (!boss) return false;
    const job: RIndexJob = { authorId, year };
    await boss.send(R_INDEX_QUEUE, job, {
      singletonKey: `r-index:${authorId}`,
      retryLimit: 1,
      retryDelay: 60,
      // Counts-mode runs make about four free calls a paper at four a second: a large one takes half an hour.
      expireInSeconds: RUN_EXPIRE_MS / 1000,
      ...(opts.startAfter ? { startAfter: opts.startAfter } : {}),
    });
    return true;
  } catch (err) {
    console.error('[rmh-research] could not queue an r-index run', err instanceof Error ? err.name : err);
    return false;
  }
}

/** The worker: measures one researcher at a time and stores the answer on their row. */
export async function registerRIndexWorker(boss: PgBoss): Promise<void> {
  await boss.createQueue(R_INDEX_QUEUE, { policy: 'short' });
  await boss.work<RIndexJob>(R_INDEX_QUEUE, { localConcurrency: 1 }, async (jobs) => {
    for (const job of jobs) {
      await runRIndex(job.data.authorId, job.data.year, {
        signal: job.signal,
        enqueue: (authorId, opts) => enqueueRIndex(authorId, job.data.year, opts),
      });
    }
  });
}
