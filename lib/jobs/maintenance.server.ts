/**
 * Scheduled maintenance for the 2026-08-05 batch. Server-only.
 *
 * Registered once from `server/jobs/index.ts` after `getBoss(true)` — the same
 * shape `registerDigestCron` uses, and for the same reason: only the worker's
 * boss instance has `schedule: true`, so the web tier (send-only) cannot
 * schedule anything.
 *
 * Everything here is idempotent and safe to run twice. pg-boss delivers
 * at-least-once, and a maintenance job that corrupts state on a duplicate
 * delivery is a maintenance job that will eventually corrupt state.
 */

import type { PgBoss } from 'pg-boss';
import { db } from '@/lib/db.server';
import { drainOutbox, sweepOutbox } from '@/lib/outbox/outbox.server';
import { sweepIdempotencyKeys } from '@/lib/api/idempotency.server';
import { flushDueHeldNotifications } from '@/lib/notify/held.server';
import { finalizeDueDeletions } from '@/lib/account/deletion.server';
import { runIndexSweep } from '@/lib/search/indexer.server';
import { fireDueReminders } from '@/lib/reminders/reminders.server';
import { computeCohortRetention } from '@/lib/ops/cohorts.server';
import { revertExpiredPileOnGuards } from '@/lib/safety/pile-on.server';
import { runDeepseekBalanceJob } from '@/lib/ai/deepseek-balance.server';
import { refundExpiredPools } from '@/lib/commerce/pools.server';
import { sweepExpiredShares } from '@/lib/rmhmusic/learn/social/share.server';

export const OUTBOX_DRAIN_QUEUE = 'outbox.drain';
export const MAINTENANCE_QUEUE = 'platform.maintenance';
export const RARITY_ROLLUP_QUEUE = 'achievements.rarity';
export const QUIET_HOURS_FLUSH_QUEUE = 'notify.quiet-hours-flush';
export const DELETION_SWEEP_QUEUE = 'account.finalize-deletions';
export const EMBEDDING_SWEEP_QUEUE = 'search.embedding-sweep';
export const REMINDER_FIRE_QUEUE = 'reminders.fire';
export const COHORT_RETENTION_QUEUE = 'ops.cohort-retention';
/**
 * Daily at 05:10 UTC — a few grouped scans over session/activity, quiet window.
 * (The jobs worker runs it at 05:25, `server/jobs/queue-policy.ts`: the
 * communities contributors rebuild also fires at 05:10.)
 */
export const COHORT_RETENTION_CRON = '10 5 * * *';

export const DEEPSEEK_BALANCE_QUEUE = 'ops.deepseek-balance';
/** Hourly at :05 UTC — one balance sample per hour for /admin/deepseek. */
export const DEEPSEEK_BALANCE_CRON = '5 * * * *';

/**
 * Every minute. The outbox is the delivery path for webhooks and
 * notifications, so its latency is user-visible — a five-minute cron would
 * mean a mention notification arriving five minutes late.
 */
export const OUTBOX_DRAIN_CRON = '* * * * *';
/** Hourly. Sweeps are housekeeping; nothing waits on them. */
export const MAINTENANCE_CRON = '17 * * * *';
/** Nightly at 03:20 UTC — a full-table count, so it goes in the quiet window. */
export const RARITY_ROLLUP_CRON = '20 3 * * *';
/**
 * Every 15 minutes. Quiet-hours windows end at whatever local time each user
 * chose, across every timezone, so the job re-checks each held row's own window
 * rather than trusting its fire time — the schedule only bounds how late a
 * flush can be, not which rows are due.
 */
export const QUIET_HOURS_FLUSH_CRON = '*/15 * * * *';
/** Daily at 04:10 UTC. Deletions are scheduled 30 days out; a few hours does not matter. */
export const DELETION_SWEEP_CRON = '10 4 * * *';
/**
 * Every five minutes (M1). Each run does one bounded batch per kind, so the
 * cadence is what decides how fast a corpus is indexed — five minutes keeps
 * new content semantically searchable within about that, while never letting
 * one run become an all-night job. A no-op when no embedding endpoint is
 * configured, which is the default.
 */
export const EMBEDDING_SWEEP_CRON = '*/5 * * * *';
/**
 * Every minute (U7). A reminder is a promise about a specific time, so its
 * lateness is bounded by this cadence; the query is one index range scan on
 * `(remindAt, firedAt)` and is empty almost every run.
 */
export const REMINDER_FIRE_CRON = '* * * * *';

/**
 * Recompute achievement rarity (F7).
 *
 * One statement rather than a read-modify-write loop: rarity is a pure
 * aggregate over `UserAchievement`, and computing it in the database avoids
 * pulling every row into Node just to count it. Banned accounts are excluded
 * from the denominator — counting them makes every achievement look rarer than
 * it is, and the number is meant to describe the live population.
 */
export async function rollUpAchievementRarity(): Promise<number> {
  const rows = await db.$executeRaw`
    INSERT INTO achievement_rarity ("achievementId", holders, pct, "computedAt")
    SELECT ua."achievementId",
           COUNT(DISTINCT ua."userId")::int,
           COUNT(DISTINCT ua."userId")::float8 / GREATEST((
             SELECT COUNT(*) FROM "user"
             WHERE "bannedUntil" IS NULL OR "bannedUntil" < now()
           ), 1)::float8,
           now()
    FROM "user_achievement" ua
    JOIN "user" u ON u.id = ua."userId"
    WHERE u."bannedUntil" IS NULL OR u."bannedUntil" < now()
    GROUP BY ua."achievementId"
    ON CONFLICT ("achievementId") DO UPDATE
      SET holders = EXCLUDED.holders,
          pct = EXCLUDED.pct,
          "computedAt" = now()
  `;
  return rows;
}

export interface MaintenanceResult {
  idempotencyKeysSwept: number;
  outboxSwept: number;
}

/** Hourly housekeeping. Each step is independent; one failing must not skip the rest. */
export async function runMaintenance(): Promise<MaintenanceResult> {
  const result: MaintenanceResult = { idempotencyKeysSwept: 0, outboxSwept: 0 };
  try {
    result.idempotencyKeysSwept = await sweepIdempotencyKeys();
  } catch (err) {
    console.error('[maintenance] idempotency sweep failed:', (err as Error)?.message);
  }
  try {
    result.outboxSwept = await sweepOutbox();
  } catch (err) {
    console.error('[maintenance] outbox sweep failed:', (err as Error)?.message);
  }
  try {
    await revertExpiredPileOnGuards();
  } catch (err) {
    console.error('[maintenance] pile-on revert failed:', (err as Error)?.message);
  }
  try {
    // Pools that expired short of their goal hold contributors' coins in
    // escrow until this runs; it had no caller before. Idempotent and safe
    // to run concurrently with itself (claims + ledger keys), and it pages
    // (50 pools per run), so an hourly cadence drains any backlog.
    await refundExpiredPools();
  } catch (err) {
    console.error('[maintenance] pool refund sweep failed:', (err as Error)?.message);
  }
  try {
    // RMH Music shared result links, 30 days after they expired (they read as gone from expiry).
    await sweepExpiredShares(Date.now());
  } catch (err) {
    console.error('[maintenance] music share sweep failed:', (err as Error)?.message);
  }
  try {
    // Sign in with RMH Studios: tokens nobody can use any more. A refresh token takes its access tokens with it.
    const expired = { expiresAt: { lt: new Date() } };
    await db.oauthAccessToken.deleteMany({ where: expired });
    await db.oauthRefreshToken.deleteMany({ where: expired });
  } catch (err) {
    console.error('[maintenance] app token sweep failed:', (err as Error)?.message);
  }
  return result;
}

/**
 * Wire the crons. Called once from the jobs worker.
 *
 * `createQueue` and `schedule` are both idempotent, so a restart re-registering
 * everything is the expected path rather than a special case.
 */
export async function registerMaintenanceCrons(boss: PgBoss): Promise<void> {
  await boss.createQueue(OUTBOX_DRAIN_QUEUE);
  await boss.createQueue(MAINTENANCE_QUEUE);
  await boss.createQueue(RARITY_ROLLUP_QUEUE);
  await boss.createQueue(QUIET_HOURS_FLUSH_QUEUE);
  await boss.createQueue(DELETION_SWEEP_QUEUE);
  await boss.createQueue(EMBEDDING_SWEEP_QUEUE);
  await boss.createQueue(REMINDER_FIRE_QUEUE);
  await boss.createQueue(COHORT_RETENTION_QUEUE);
  await boss.createQueue(DEEPSEEK_BALANCE_QUEUE);

  await boss.schedule(OUTBOX_DRAIN_QUEUE, OUTBOX_DRAIN_CRON, {}, { tz: 'UTC' });
  await boss.schedule(MAINTENANCE_QUEUE, MAINTENANCE_CRON, {}, { tz: 'UTC' });
  await boss.schedule(RARITY_ROLLUP_QUEUE, RARITY_ROLLUP_CRON, {}, { tz: 'UTC' });
  await boss.schedule(QUIET_HOURS_FLUSH_QUEUE, QUIET_HOURS_FLUSH_CRON, {}, { tz: 'UTC' });
  await boss.schedule(DELETION_SWEEP_QUEUE, DELETION_SWEEP_CRON, {}, { tz: 'UTC' });
  await boss.schedule(EMBEDDING_SWEEP_QUEUE, EMBEDDING_SWEEP_CRON, {}, { tz: 'UTC' });
  await boss.schedule(REMINDER_FIRE_QUEUE, REMINDER_FIRE_CRON, {}, { tz: 'UTC' });
  await boss.schedule(COHORT_RETENTION_QUEUE, COHORT_RETENTION_CRON, {}, { tz: 'UTC' });
  await boss.schedule(DEEPSEEK_BALANCE_QUEUE, DEEPSEEK_BALANCE_CRON, {}, { tz: 'UTC' });

  await boss.work(QUIET_HOURS_FLUSH_QUEUE, async () => {
    await flushDueHeldNotifications();
  });

  await boss.work(DELETION_SWEEP_QUEUE, async () => {
    await finalizeDueDeletions();
  });

  await boss.work(EMBEDDING_SWEEP_QUEUE, async () => {
    await runIndexSweep();
  });

  await boss.work(COHORT_RETENTION_QUEUE, async () => {
    await computeCohortRetention();
  });

  await boss.work(DEEPSEEK_BALANCE_QUEUE, async () => {
    await runDeepseekBalanceJob();
  });

  await boss.work(REMINDER_FIRE_QUEUE, async () => {
    await fireDueReminders();
  });

  await boss.work(OUTBOX_DRAIN_QUEUE, async () => {
    // Drain repeatedly within the tick while there is still work, so a backlog
    // clears in one minute rather than 50 events per minute.
    for (let pass = 0; pass < 20; pass++) {
      const result = await drainOutbox(50);
      if (result.claimed === 0) break;
    }
  });

  await boss.work(MAINTENANCE_QUEUE, async () => {
    await runMaintenance();
  });

  await boss.work(RARITY_ROLLUP_QUEUE, async () => {
    await rollUpAchievementRarity();
  });
}
