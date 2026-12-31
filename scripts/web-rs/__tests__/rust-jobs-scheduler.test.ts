/**
 * The scheduler of `rmh-jobs` (`JOBS_RUST=scheduler`) against pg-boss itself. What Node calls as its workers start is
 * held to `sched/plan.json`, and the statements to `sched/sql.json`, without a database. With one (see
 * `jobs-harness.ts`), the rows each side leaves are compared, and two schedulers run at once.
 */
import { execFile } from "node:child_process";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { promisify } from "node:util";
import { Client } from "pg";
import { PgBoss } from "pg-boss";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { target, written } from "../gen-pgboss-sql.mjs";

// pg-boss's own, which it reads its schedules with.
const { CronExpressionParser } = createRequire(
  createRequire(__filename).resolve("pg-boss"),
)("cron-parser") as {
  CronExpressionParser: {
    parse(
      cron: string,
      options: object,
    ): { next(): { toDate(): Date }; includesDate(at: Date): boolean };
  };
};
const binary = join(__dirname, "../../../web-rs/target/debug/rmh-jobs");
const run = promisify(execFile);
const built = await run(binary, ["schedule", "plan"], { env: {} }).then(
  () => true,
  () => false,
);

const node = vi.hoisted(() => {
  const calls: unknown[][] = [];
  const boss = {
    createQueue: async (name: string, options?: object) =>
      void calls.push(["create", name, options ?? {}]),
    schedule: async (
      name: string,
      cron: string,
      data: unknown,
      options: unknown,
    ) => void calls.push(["schedule", name, cron, data, options]),
    unschedule: async (name: string) => void calls.push(["unschedule", name]),
    deleteQueue: async (name: string) => void calls.push(["delete", name]),
    work: async () => "",
    send: async () => "",
    stop: async () => {},
    offWork: async () => {},
    on: () => {},
  };
  return { calls, boss };
});
vi.mock("@/lib/jobs/boss.server", async (real) => ({
  ...(await real<object>()),
  getBoss: async () => node.boss,
}));
vi.mock("../../../server/discord-bot/bot", () => ({
  DiscordBot: class {
    start = async () => {};
  },
  loadBotConfig: () => ({}),
}));
vi.mock("../../../lib/oncall/checks.server", () => ({
  startOncallChecks: () => () => {},
}));
vi.mock("../../../lib/ops/metrics-store.server", async (real) => ({
  ...(await real<object>()),
  startMetricsRollup: () => () => {},
}));
vi.mock("../../../lib/perf/publish.server", async (real) => ({
  ...(await real<object>()),
  startPerfPublisher: () => {},
}));

/** What the three workers call as they start with this environment, in Node. */
async function started(env: Record<string, string>) {
  vi.resetModules();
  node.calls.length = 0;
  for (const [name, value] of Object.entries(env)) vi.stubEnv(name, value);
  await import("../../../server/jobs/index");
  // The last thing each does: the retired queue, the ladder's one queue, the Med Schools' fourteen.
  await vi.waitFor(
    () => expect(node.calls.some(([kind]) => kind === "delete")).toBe(true),
    30_000,
  );
  await import("../../../server/ladder-worker/index");
  await vi.waitFor(
    () =>
      expect(node.calls.some(([, name]) => name === "ladder.pipeline")).toBe(
        true,
      ),
    30_000,
  );
  await import("../../../server/medschools-worker/index");
  await vi.waitFor(
    () =>
      expect(
        node.calls.filter(
          ([kind, n]) =>
            kind === "schedule" && String(n).startsWith("medschools."),
        ).length,
      ).toBe(14),
    30_000,
  );
  vi.unstubAllEnvs();
  return [...node.calls];
}

const everything = {
  NODE_ENV: "production",
  DISCORD_BOT_TOKEN: "t",
  DEEPSEEK_API_KEY: "k",
  RMX_INTERNAL_SECRET: "s",
};
const environments: Record<string, Record<string, string>> = {
  "everything on": everything,
  "nothing set": {
    NODE_ENV: "test",
    DISCORD_BOT_TOKEN: "",
    DISCORD_ACTIVITY_BOT_TOKEN: "",
    DEEPSEEK_API_KEY: "",
    RMX_INTERNAL_SECRET: "",
  },
  "other times": {
    ...everything,
    STREAK_REMINDER_INTERVAL_MINUTES: "150",
    ALEX_TICK_INTERVAL: "1h30m",
    DISCORD_WATCH_FLUSH_INTERVAL: "7m",
    BOT_POST_TICK_MS: "5400000",
    BOT_DM_TICK_MS: "420000",
    LADDER_CRON_SCHEDULE: " 5 3 * * * ",
    MEDSCHOOLS_CYCLETRACK_CRON: "9 */2 * * *",
    MEDSCHOOLS_SDN_LIVE_CRON: "1 2 * * 3",
  },
  "streaks off": { ...everything, STREAK_REMINDER_ENABLED: "false" },
};

describe.skipIf(!built)("what rmh-jobs writes as it starts", () => {
  beforeAll(() => {
    vi.stubEnv("DATABASE_URL", "postgres://x:x@127.0.0.1:1/x");
  });

  it.each(Object.entries(environments))(
    "is what Node calls: %s",
    async (_, env) => {
      const theirs = await started(env);
      const ours = await run(binary, ["schedule", "plan"], { env });
      // The same calls, in whatever order.
      const ordered = (_: string, value: unknown) =>
        value && typeof value === "object" && !Array.isArray(value)
          ? Object.fromEntries(Object.entries(value).sort())
          : value;
      const sorted = (calls: unknown[]) =>
        calls.map((call) => JSON.stringify(call, ordered)).sort();
      expect(sorted(JSON.parse(ours.stdout) as unknown[])).toEqual(
        sorted(theirs),
      );
    },
    120_000,
  );

  it("reads a cron as cron-parser does", async () => {
    const crons = [
      ...new Set(
        (await started(everything))
          .filter(([kind]) => kind === "schedule")
          .map((call) => String(call[2])),
      ),
      "0 0 13 * 5",
      "*/7 */5 */3 */2 *",
      "15 3 1-7 jan,jul mon-fri",
      "0 12 * * 7",
      "3/20 * */1 * 2",
    ];
    // Every minute a cron of ours names within a year, and its neighbours.
    for (const cron of crons) {
      const walk = CronExpressionParser.parse(cron, {
        tz: "UTC",
        currentDate: new Date("2026-12-31T00:00:00Z"),
      });
      const moments: number[] = [];
      for (let i = 0; i < 80; i += 1) {
        const at = walk.next().toDate().getTime();
        moments.push(
          at - 60_000,
          at,
          at + 59_000,
          at + 3_600_000,
          at + 86_400_000,
        );
      }
      const ours = await run(
        binary,
        ["schedule", "due", cron, ...moments.map(String)],
        { env: {} },
      );
      const theirs = moments.map((at) =>
        CronExpressionParser.parse(cron, { tz: "UTC" }).includesDate(
          new Date(at - (at % 60_000)),
        ),
      );
      expect(JSON.parse(ours.stdout), cron).toEqual(theirs);
    }
  }, 120_000);
});

it("runs the statements of the installed pg-boss", async () => {
  expect(readFileSync(target, "utf8")).toBe(await written());
});

const given = process.env.RUST_JOBS_DATABASE_URL;

describe.skipIf(!given || !built)("beside pg-boss on a database", () => {
  const address = new URL(given ?? "postgres://localhost/x");
  const admin = new URL(address);
  admin.pathname = "/postgres";
  const databases = ["sched_node", "sched_rust"].map(
    (suffix) => `${address.pathname.slice(1)}_${suffix}`,
  );
  const [theirs, ours] = databases.map((name) => {
    const url = new URL(address);
    url.pathname = `/${name}`;
    return url.toString();
  }) as [string, string];
  const clients = [theirs, ours].map(
    (connectionString) => new Client({ connectionString }),
  );
  const [a, b] = clients as [Client, Client];
  let boss: PgBoss;
  const rust = (args: string[], env: Record<string, string> = {}) =>
    run(binary, args, { env: { DATABASE_URL: ours, ...everything, ...env } });
  const instance = async (connectionString: string) => {
    const made = new PgBoss({
      connectionString,
      supervise: false,
      schedule: false,
    });
    made.on("error", () => {});
    return made.start();
  };
  const both = async (sql: string) => [
    (await a.query(sql)).rows,
    (await b.query(sql)).rows,
  ];
  const same = async (sql: string) => {
    const [x, y] = await both(sql);
    expect(y).toEqual(x);
    return y!;
  };
  const jobs = `select name, state, data, priority, singleton_key, retry_limit, retry_delay, retry_backoff, expire_seconds,
    deletion_seconds, policy, dead_letter, output, retry_count, singleton_on is null as unslotted
    from pgboss.job order by name, state, data::text, singleton_key`;

  beforeAll(async () => {
    const root = new Client({ connectionString: admin.toString() });
    await root.connect();
    for (const name of databases) {
      await root.query(`drop database if exists "${name}" with (force)`);
      await root.query(`create database "${name}"`);
    }
    await root.end();
    boss = await instance(theirs);
    await (await instance(ours)).stop({ graceful: false });
    await a.connect();
    await b.connect();
  }, 120_000);
  afterAll(async () => {
    await boss?.stop({ graceful: false });
    await a.end();
    await b.end();
  });

  it("writes the queue and schedule rows Node writes", async () => {
    vi.stubEnv("DATABASE_URL", theirs);
    for (const [kind, name, ...rest] of await started(everything)) {
      if (kind === "create")
        await boss.createQueue(String(name), rest[0] as object);
      if (kind === "schedule")
        await boss.schedule(
          String(name),
          String(rest[0]),
          rest[1] as object,
          rest[2] as object,
        );
    }
    // Node's timekeeper makes this one.
    await boss.createQueue("__pgboss__send-it");
    await rust(["schedule", "apply"]);
    const queues =
      await same(`select name, policy, retry_limit, retry_delay, retry_backoff, retry_delay_max,
      expire_seconds, retention_seconds, deletion_seconds, dead_letter, partition, table_name, heartbeat_seconds, notify,
      warning_queued from pgboss.queue order by name`);
    expect(queues.length).toBeGreaterThan(120);
    const schedules = await same(
      "select name, key, kind, cron, timezone, data, options from pgboss.schedule order by name",
    );
    expect(schedules.length).toBeGreaterThan(100);
  }, 120_000);

  /** Every schedule due now and never sent, on both sides. Away from the turn of a minute, so that both see one. */
  async function due() {
    const second = new Date().getUTCSeconds();
    if (second > 45)
      await new Promise((done) => setTimeout(done, (61 - second) * 1000));
    for (const client of clients) {
      await client.query("delete from pgboss.job");
      await client.query(
        "update pgboss.schedule set cron = '* * * * *', sent_on = null, last_job_id = null",
      );
      await client.query("update pgboss.version set cron_on = null");
    }
  }

  it("fires what Node's timekeeper fires", async () => {
    await due();
    const node = new PgBoss({
      connectionString: theirs,
      supervise: false,
      schedule: true,
    });
    node.on("error", () => {});
    await node.start();
    await vi.waitFor(async () => {
      const sent = await a.query(
        "select count(*)::int as n from pgboss.schedule where sent_on is null",
      );
      expect(sent.rows[0].n).toBe(0);
    }, 20_000);
    await node.stop({ graceful: true });
    await rust(["schedule", "tick"]);
    const rows = await same(jobs);
    expect(rows.length).toBeGreaterThan(200);
    await same(
      "select name, sent_on is not null as sent, last_job_id is not null as noted from pgboss.schedule order by name",
    );
  }, 120_000);

  it("fires a cron once with two schedulers, and with Node beside them", async () => {
    await due();
    // Each pass is let past the claim on the minute, so that only the cursor and the slot stand between them.
    const again = () => b.query("update pgboss.version set cron_on = null");
    const node = new PgBoss({
      connectionString: ours,
      supervise: false,
      schedule: true,
    });
    node.on("error", () => {});
    await Promise.all([
      rust(["schedule", "tick"]),
      rust(["schedule", "tick"]),
      node.start(),
    ]);
    for (let i = 0; i < 3; i += 1) {
      await again();
      await Promise.all([
        rust(["schedule", "tick"]),
        rust(["schedule", "tick"]),
      ]);
    }
    await node.stop({ graceful: true });
    const minutes = await b.query(
      "select name, singleton_on, count(*)::int as n from pgboss.job where name <> '__pgboss__send-it' group by 1, 2 having count(*) > 1",
    );
    expect(minutes.rows).toEqual([]);
    const fired = await b.query(
      "select count(distinct name)::int as n from pgboss.job where name <> '__pgboss__send-it'",
    );
    expect(fired.rows[0].n).toBeGreaterThan(100);
  }, 120_000);

  /** Jobs that timed out, lost their heartbeat, are past keeping or are waiting, the same on both sides. */
  async function stale() {
    for (const client of clients) {
      await client.query("delete from pgboss.job; delete from pgboss.schedule");
      await client.query(
        `select pgboss.create_queue('t.dead', '{"policy":"standard"}')`,
      );
      await client.query(
        `select pgboss.create_queue('t.work', '{"policy":"standard","retryLimit":1,"deadLetter":"t.dead"}')`,
      );
      await client.query(
        "update pgboss.queue set monitor_on = null, monitor_claim_on = null, maintain_on = null",
      );
      await client.query("update pgboss.version set reindex_on = now()");
      await client.query(`insert into pgboss.job (name, data, state, started_on, heartbeat_on, heartbeat_seconds,
          expire_seconds, retry_count, retry_limit, retry_delay, completed_on, deletion_seconds, keep_until, dead_letter)
        values
          ('t.work', '{"j":"retried"}', 'active', now() - interval '1h', null, null, 60, 0, 1, 0, null, 3600, now() + interval '1d', 't.dead'),
          ('t.work', '{"j":"buried"}', 'active', now() - interval '1h', null, null, 60, 1, 1, 0, null, 3600, now() + interval '1d', 't.dead'),
          ('t.work', '{"j":"silent"}', 'active', now(), now() - interval '1h', 30, 900, 0, 0, 0, null, 3600, now() + interval '1d', null),
          ('t.work', '{"j":"running"}', 'active', now(), null, null, 900, 0, 1, 0, null, 3600, now() + interval '1d', null),
          ('t.work', '{"j":"old"}', 'completed', now() - interval '2d', null, null, 900, 0, 1, 0, now() - interval '2d', 3600, now(), null),
          ('t.work', '{"j":"kept"}', 'completed', now(), null, null, 900, 0, 1, 0, now() - interval '1m', 3600, now(), null),
          ('t.work', '{"j":"never"}', 'created', null, null, null, 900, 0, 1, 0, null, 3600, now() - interval '1m', null),
          ('t.work', '{"j":"waiting"}', 'created', null, null, null, 900, 0, 1, 0, null, 3600, now() + interval '1d', null)`);
    }
  }
  const counts = `select name, queued_count, ready_count, active_count, failed_count, deferred_count, total_count,
    retained_count, monitor_on is not null as monitored, maintain_on is not null as maintained
    from pgboss.queue where name like 't.%' order by name`;

  it("supervises as Node does", async () => {
    await stale();
    await boss.supervise();
    await rust(["schedule", "supervise"]);
    const rows = await same(jobs);
    const state = (j: string) =>
      rows
        .filter((row) => row.data?.j === j)
        .map((row) => `${row.name}:${row.state}`);
    expect(state("retried")).toEqual(["t.work:retry"]);
    expect(state("buried")).toEqual(["t.dead:created", "t.work:failed"]);
    expect(state("silent")).toEqual(["t.work:failed"]);
    expect(state("old")).toEqual([]);
    expect(state("never")).toEqual([]);
    expect(state("kept")).toEqual(["t.work:completed"]);
    await same(counts);
  }, 120_000);

  it("fails a job once with two supervisors and Node at once", async () => {
    await stale();
    const [node] = [await instance(ours)];
    await Promise.all([
      rust(["schedule", "supervise"]),
      rust(["schedule", "supervise"]),
      node.supervise(),
    ]);
    await node.stop({ graceful: false });
    const rows = await b.query(jobs);
    expect(
      rows.rows.filter((row) => row.name === "t.dead").map((row) => row.data.j),
    ).toEqual(["buried"]);
    expect(rows.rows.filter((row) => row.data?.j === "retried")).toHaveLength(
      1,
    );
  }, 120_000);

  it("does nothing on a schema it was not written for", async () => {
    await b.query("update pgboss.version set version = version + 1");
    await expect(rust(["schedule", "apply"])).rejects.toMatchObject({
      stderr: expect.stringContaining("schema"),
    });
    await b.query("update pgboss.version set version = version - 1");
  });
});
