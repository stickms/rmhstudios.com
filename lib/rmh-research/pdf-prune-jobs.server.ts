/**
 * The `research.pdf-prune` cron: once a day the jobs worker deletes the reader's stored open-access PDFs that are
 * older than 30 days (`pruneStoredPdfs` in `scholar/pdf.server.ts`, bounded per run). A paper opened after its copy
 * went is fetched again. One row in server/jobs/index.ts.
 */
import type { PgBoss } from 'pg-boss';
import { pruneStoredPdfs } from '@/lib/rmh-research/scholar/pdf.server';

export const PDF_PRUNE_QUEUE = 'research.pdf-prune';
/** Daily at 04:37 UTC, in the quiet window and off the hour. */
export const PDF_PRUNE_CRON = '37 4 * * *';

/** One run. Counts only in the log: no paper ids. */
async function runPdfPrune(): Promise<void> {
  const s = await pruneStoredPdfs();
  console.warn(
    `[research-pdf-prune] listed=${s.listed} expired=${s.expired} deleted=${s.deleted} failed=${s.failed} capped=${s.capped}`,
  );
}

export async function registerPdfPruneCron(boss: PgBoss): Promise<void> {
  // One run at a time and no retries: a run that failed is simply tomorrow's run, which starts from the listing again.
  await boss.createQueue(PDF_PRUNE_QUEUE, { policy: 'exclusive', retryLimit: 0, expireInSeconds: 60 * 60 });
  await boss.schedule(PDF_PRUNE_QUEUE, PDF_PRUNE_CRON, {}, { tz: 'UTC' });
  await boss.work(PDF_PRUNE_QUEUE, async () => {
    await runPdfPrune();
  });
}
