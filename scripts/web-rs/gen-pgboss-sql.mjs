// The statements `rmh-jobs` runs as the scheduler, as the installed pg-boss writes them, so that both sides claim,
// lock and fire in the same words. Run after a change of pg-boss: `node scripts/web-rs/gen-pgboss-sql.mjs`.
// `rust-jobs-scheduler.test.ts` fails while the file is out of date.
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
export const target = join(root, "web-rs/crates/jobs/src/sched/sql.json");

export async function statements() {
  const entry = createRequire(join(root, "package.json")).resolve("pg-boss");
  const plans = await import(
    pathToFileURL(join(dirname(entry), "plans.js")).href
  );
  const { version, pgboss } = JSON.parse(
    readFileSync(join(dirname(entry), "../package.json"), "utf8"),
  );
  // Stand-ins that Rust replaces: the schema, the job table, a queue, a list of queues, an id, a moment.
  const s = "pgb_s";
  const t = "pgb_t";
  const q = ["__queues__"];
  const n = "__name__";
  const after = "__after__";
  const before = 1234567;
  const walk = { retainedBefore: before, backend: "postgres" };
  const text = (query) => (typeof query === "string" ? query : query.text);
  return {
    version,
    schema: pgboss.schema,
    create_queue: plans.createQueue(s, n, "__options__"),
    schedule: plans.schedule(s),
    unschedule: plans.unschedule(s),
    delete_queue: plans.deleteQueue(s, n, false, true),
    cron_claim: plans.trySetCronTime(s, 30),
    schedules: plans.getSchedules(s),
    send_scheduled: plans.sendScheduledJobs(s),
    last_job_ids: plans.setScheduleLastJobIds(s),
    now: plans.getTime(s),
    delta_lag_ms: String(plans.DELTA_LAG_SECONDS * 1000),
    monitor_claim: text(plans.trySetQueueMonitorTime(s, q, 60, true)),
    cache_stats: plans.cacheQueueStats(s, t, q, false, false, {
      resetMax: plans.deltaResetMax(60),
    }),
    expire: plans.failJobsByTimeout(s, t, q),
    heartbeat: plans.failJobsByHeartbeat(s, t, q),
    backoff: text(plans.setMonitorBackoff(s, 0)),
    maintain_claim: text(plans.trySetQueueDeletionTime(s, q, 86400, true)),
    maintain_release: text(plans.releaseQueueDeletionTime(s, q, "", true)),
    deletion: plans.deletion(s, t, n, walk),
    deletion_after: plans.deletion(s, t, n, { ...walk, after }),
    retained_set: plans.setRetainedCount(s, t),
    retained_reduce: plans.reduceRetainedCount(s),
    children: plans.cleanupDependencies(s, t, n, "child"),
    children_after: plans.cleanupDependencies(s, t, n, "child", { after }),
    parents: plans.cleanupDependencies(s, t, n, "parent"),
    parents_after: plans.cleanupDependencies(s, t, n, "parent", { after }),
    edgeless: plans.clearEdgelessBlocking(s, t),
    instances_old: plans.deleteOldInstances(s, plans.INSTANCE_RETENTION_DAYS),
    instances_dead: plans.trimDeadInstances(s, plans.INSTANCE_DEAD_KEPT),
    reindex_claim: plans.trySetReindexTime(s, 86400),
    bloated: plans.getBloatedIndexes(s, [t]),
    reindex_leftovers: plans.getReindexLeftovers(s, [t]),
    reindex: plans.reindexIndex(s, n),
    drop_index: plans.dropIndexConcurrently(s, n),
    reindex_max_bytes: String(plans.REINDEX_DEFAULTS.maxIndexBytes),
    expiry_batch: String(plans.EXPIRY_BATCH_SIZE),
    edgeless_batch: String(plans.CLEAR_EDGELESS_BATCH_SIZE),
  };
}

export const written = async () =>
  `${JSON.stringify(await statements(), null, 1)}\n`;

if (process.argv[1] === fileURLToPath(import.meta.url))
  writeFileSync(target, await written());
