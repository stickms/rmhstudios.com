/**
 * pg-boss job queue (server-only) — the durable async backbone (rewrite R2-T1).
 *
 * A Postgres-backed queue so best-effort, off-the-hot-path work (engagement
 * progression today; media transcode, retention, fan-out later) runs in the
 * background instead of blocking the request. It rides the existing Postgres —
 * no new infrastructure, and it's covered by the same backups.
 *
 * Graceful by design: when `DATABASE_URL` is unset or pg-boss fails to start,
 * `getBoss()` resolves to `null` and callers fall back to running the work
 * inline (see `enqueueProgression`), so a missing/broken queue never drops the
 * side effect — it just moves back onto the request path.
 *
 * Producers (the web tier) get a send-only instance (`supervise:false`) with a
 * tiny pool; the dedicated `jobs` worker gets the supervising instance.
 */
import { PgBoss } from 'pg-boss';

const CONN = process.env.DATABASE_URL;
const SCHEMA = process.env.PGBOSS_SCHEMA || 'pgboss';
/** The schema pg-boss keeps its tables in; the admin jobs console reads them directly. */
export const PGBOSS_SCHEMA = SCHEMA;

/** Best-effort engagement progression (achievements/XP/quests/webhook). */
export const PROGRESSION_QUEUE = 'engagement.progression';
const QUEUES = [PROGRESSION_QUEUE];

/**
 * With `scheduler` in `JOBS_RUST`, `rmh-jobs` writes the schedules, fires them and supervises (docs/rust-jobs.md). No
 * instance here does any of the three; queues are still created, which changes nothing when they exist.
 */
const rustSchedules = () => (process.env.JOBS_RUST ?? '').split(',').some((name) => name.trim() === 'scheduler');

/**
 * Memoised per mode. A single promise used to be cached for whichever mode was
 * asked first, so a later `getBoss(true)` silently got a send-only instance;
 * and a failed start was cached forever, so one blip at boot meant the queue
 * was never used again by that process.
 */
const bossPromises: { worker: Promise<PgBoss | null> | null; producer: Promise<PgBoss | null> | null } = {
  worker: null,
  producer: null,
};
/** When each mode last failed to start; a retry is allowed after RETRY_AFTER_MS. */
const failedAt: { worker: number | null; producer: number | null } = { worker: null, producer: null };
const RETRY_AFTER_MS = 30_000;

async function create(worker: boolean): Promise<PgBoss | null> {
  if (!CONN) return null;
  try {
    const supervising = worker && !rustSchedules();
    const boss = new PgBoss({
      connectionString: CONN,
      schema: SCHEMA,
      // Only the dedicated worker performs maintenance/scheduling; producers
      // just insert jobs, so they skip the supervisor loops and use a tiny pool.
      supervise: supervising,
      schedule: supervising,
      max: worker ? 8 : 2,
      application_name: worker ? 'rmh-jobs' : 'rmh-web-producer',
    });
    if (rustSchedules()) {
      const theirs = async () => undefined;
      Object.assign(boss, { schedule: theirs, unschedule: theirs, deleteQueue: theirs });
    }
    boss.on('error', (e: Error) => console.error('[pg-boss] error:', e?.message));
    try {
      await boss.start();
      // createQueue is idempotent — safe for both producer and worker to call.
      for (const q of QUEUES) await boss.createQueue(q);
    } catch (e) {
      // Don't leave a half-started instance (pool, timers) behind a retry.
      await boss.stop({ graceful: false }).catch(() => undefined);
      throw e;
    }
    return boss;
  } catch (e) {
    console.error('[pg-boss] start failed; jobs will run inline:', (e as Error)?.message);
    return null;
  }
}

/**
 * The shared pg-boss instance for this process (memoised). Pass `worker=true`
 * from the `jobs` container to enable maintenance; the web tier calls it with
 * the default (send-only). Resolves to `null` when the queue is unavailable so
 * callers can fall back to inline execution.
 */
export function getBoss(worker = false): Promise<PgBoss | null> {
  const mode = worker ? 'worker' : 'producer';
  // A producer can send through the worker instance; never the reverse.
  if (!worker && bossPromises.worker && failedAt.worker === null) return bossPromises.worker;
  const failed = failedAt[mode];
  if (bossPromises[mode] && failed !== null && Date.now() - failed >= RETRY_AFTER_MS) {
    bossPromises[mode] = null;
    failedAt[mode] = null;
  }
  if (!bossPromises[mode]) {
    bossPromises[mode] = create(worker).then((boss) => {
      if (!boss && CONN) failedAt[mode] = Date.now();
      return boss;
    });
  }
  return bossPromises[mode]!;
}
