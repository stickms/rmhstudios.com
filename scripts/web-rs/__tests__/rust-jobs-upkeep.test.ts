/**
 * The upkeep queues of `rmh-jobs` beside Node's (see `jobs-harness.ts`). Stored files are a folder of this test's own
 * and DeepSeek is a server on this machine.
 */
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { dirname, join, relative } from "node:path";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { ago, jobsDatabase, NOW, type Register } from "./jobs-harness";

const store = vi.hoisted(() => {
  for (const name of ["S3_ENDPOINT", "S3_BUCKET", "CDN_PURGE_URL", "REDIS_URL"]) delete process.env[name];
  const dir = `${process.env.TMPDIR ?? "/tmp"}/rust-jobs-upkeep-${process.pid}`;
  process.env.LOCAL_STORAGE_DIR = dir;
  return dir;
});

const { url, client, rust, compare } = jobsDatabase("upkeep");

const q = (value: string) => `'${value}'`;
const user = (id: string) => `insert into "user" (id, "updatedAt", "createdAt") values ('${id}', now(), '${ago(200)}')`;

// ── platform.maintenance and the prunes ──
const maintenance = () => [
  user("a"),
  user("b"),
  user("c"),
  `insert into user_profile (id, "userId", coins, "updatedAt") values ('pa', 'a', 10, '${ago(1)}')`,
  ...[2, 0].map(
    (days, i) =>
      `insert into site_idempotency_key (id, "userId", idempotency, method, path, "requestHash", "createdAt")
       values ('k${i}', 'a', 'x${i}', 'POST', '/p', 'h', '${ago(days)}')`,
  ),
  ...[8, 1].map(
    (days) => `insert into outbox_event (topic, payload, "deliveredAt") values ('t', '{}', '${ago(days)}')`,
  ),
  ...["EVERYONE", "FOLLOWING"].map(
    (now, i) =>
      `insert into rmheet (id, "userId", content, "replyControl", "updatedAt") values ('r${i}', 'a', 'x', '${now}', '${ago(3)}')`,
  ),
  ...[0, 1].map(
    (i) =>
      `insert into pile_on_guard ("postId", "authorId", status, "previousControl", "expiresAt")
       values ('r${i}', 'a', 'ACTIVE', 'EVERYONE', '${ago(1)}')`,
  ),
  // Expired short of its goal; still open; already settled.
  ...[
    ["due", ago(1), "null"],
    ["open", ago(-3), "null"],
    ["paid", ago(2), q(ago(2))],
  ].map(
    ([id, ends, settled]) =>
      `insert into pool (id, "creatorId", purpose, "goalCoins", raised, "expiresAt", "settledAt")
       values ('${id}', 'a', 'creator-tip', 1000, 30, '${ends}', ${settled})`,
  ),
  ...[
    ["due", "a", 5, "null"],
    ["due", "b", 7, "null"],
    ["due", "b", 9, q(ago(1))],
    ["open", "c", 11, "null"],
    ["paid", "c", 13, "null"],
  ].map(
    ([pool, who, coins, refunded]) =>
      `insert into pool_contribution ("poolId", "userId", coins, "refundedAt") values ('${pool}', '${who}', ${coins}, ${refunded})`,
  ),
  ...[31, 29].map(
    (days) =>
      `insert into music_share (id, token, "userId", kind, subject, "rowId", payload, "expiresAt")
       values ('m${days}', 't${days}', 'a', 'song', 's', 'r', '{}', '${ago(days)}')`,
  ),
  `insert into oauth_client (id, "clientId", "redirectUris") values ('o', 'cl', '{}')`,
  ...[1, -1].map(
    (days, i) =>
      `insert into oauth_refresh_token (id, token, "clientId", "userId", "expiresAt", "createdAt", scopes)
       values ('rt${i}', 'r${i}', 'cl', 'a', '${ago(days)}', '${ago(5)}', '{}')`,
  ),
  ...[
    ["x0", "'rt0'", -1],
    ["x1", "'rt1'", -1],
    ["x2", "null", 1],
  ].map(
    ([id, refresh, days]) =>
      `insert into oauth_access_token (id, token, "clientId", "refreshId", "expiresAt", "createdAt", scopes)
       values ('${id}', '${id}', 'cl', ${refresh}, '${ago(days as number)}', '${ago(5)}', '{}')`,
  ),
];

compare({
  tables: [
    "user", "user_profile", "coin_transaction", "site_idempotency_key", "outbox_event", "rmheet", "pile_on_guard",
    "pool", "pool_contribution", "music_share", "oauth_client", "oauth_refresh_token", "oauth_access_token",
  ],
  clocked: { coin_transaction: ["id", "createdAt"], user_profile: ["id", "createdAt", "updatedAt"] },
  seed: maintenance,
  register: async () => [(await import("@/lib/jobs/maintenance.server")).registerMaintenanceCrons as Register],
  jobs: [{ name: "platform.maintenance" }],
});

const communities = () => [
  user("a"),
  `insert into community (id, slug, name, "createdById") values ('c', 'c', 'c', 'a')`,
  `insert into community_mod_action ("communityId", action, "createdAt")
   select 'c', 'x', '${ago(366)}' from generate_series(1, 1500)`,
  `insert into community_mod_action ("communityId", action, "createdAt") values ('c', 'x', '${ago(364)}')`,
];

compare({
  tables: ["user", "community", "community_mod_action"],
  seed: communities,
  register: async () => [(await import("@/lib/communities/jobs.server")).registerCommunityCrons as Register],
  jobs: [{ name: "communities.modlog-prune" }],
});

const cohorts = () => [
  // Signups in two whole weeks of the window, one bot, and activity by both routes.
  ...[
    ["a", 30, false],
    ["b", 30, false],
    ["c", 9, false],
    ["bot", 9, true],
    ["old", 200, false],
  ].map(
    ([id, days, bot]) =>
      `insert into "user" (id, "isBot", "updatedAt", "createdAt") values ('${id}', ${bot}, now(), '${ago(days as number)}')`,
  ),
  ...[
    ["a", 28],
    ["a", 9],
    ["c", 1],
    ["bot", 1],
  ].map(
    ([who, days]) =>
      `insert into activity ("userId", verb, kind, "entityId", at)
       values ('${who}', (enum_range(null::"ActivityVerb"))[1], 'k', 'e${days}', '${ago(days as number)}')`,
  ),
  `insert into session (id, "userId", token, "expiresAt", "updatedAt", "createdAt")
   values ('s', 'b', 's', '${ago(-1)}', now(), '${ago(16)}')`,
];

compare({
  tables: ["user", "activity", "session", "cohort_retention"],
  seed: cohorts,
  register: async () => [(await import("@/lib/jobs/maintenance.server")).registerMaintenanceCrons as Register],
  jobs: [{ name: "ops.cohort-retention" }],
});

// ── the balance ──
/** Filled in once the fake server has a port. */
const balanceEnv: Record<string, string> = {};
const asked = { list: [] as string[], answer: "" };
let deepseek: Server;
beforeAll(async () => {
  deepseek = createServer((request, response) => {
    asked.list.push(`${request.method} ${request.url} ${request.headers.authorization}`);
    response.writeHead(200, { "content-type": "application/json" });
    response.end(asked.answer);
  });
  await new Promise<void>((done) => deepseek.listen(0, "127.0.0.1", done));
  balanceEnv.DEEPSEEK_BASE_URL = `http://127.0.0.1:${(deepseek.address() as AddressInfo).port}/v1/`;
  balanceEnv.DEEPSEEK_API_KEY = "test-key";
  const row = (currency: string, total: string) => ({
    currency,
    total_balance: total,
    granted_balance: "0.00",
    topped_up_balance: " 12.345678 ",
  });
  asked.answer = JSON.stringify({ is_available: true, balance_infos: [row("USD", "110.00"), row("CNY", "3")] });
});
afterAll(() => {
  deepseek?.close();
});

const balances = () =>
  [401, 399].map(
    (days) =>
      `insert into deepseek_balance_snapshot (id, "createdAt", "hourBucket", currency, "isAvailable",
         "totalBalance", "grantedBalance", "toppedUpBalance", source)
       values ('d${days}', '${ago(days)}', '${ago(days)}', 'USD', true, 1, 1, 1, 'cron')`,
  );

// ── stored files ──
const files = (root = store): string[] =>
  !existsSync(root)
    ? []
    : readdirSync(root, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) => relative(store, join(entry.parentPath, entry.name)))
        .sort();

/** A file written `days` ago. */
function put(key: string, days: number) {
  const file = join(store, key);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, "x");
  const at = new Date(NOW.getTime() - days * 86_400_000);
  utimesSync(file, at, at);
}
function plant() {
  rmSync(store, { recursive: true, force: true });
  for (const key of ["a", "b", "c", "kept", "linked", "post", "fresh", "gone", "recent", "lost"])
    put(`rmharks/${key}.webp`, 100);
  put("rmharks/a-400.webp", 100);
  put("card-sound/s.mp3", 100);
  put("user-avatars/z.webp", 100);
  put("profile-pronunciation/a.webm", 8);
  put("profile-pronunciation/named.webm", 8);
  put("profile-pronunciation/new.webm", 6);
  put("rmh-research/pdf/old.pdf", 31);
  put("rmh-research/pdf/old.json", 31);
  put("rmh-research/pdf/new.pdf", 29);
}

const media = (id: string, key: string, status: string, days: number, post = "null", attached = "null") =>
  `insert into "Media" (id, "userId", key, url, "contentType", bytes, status, "createdAt", "postId", "attachedAt")
   values ('${id}', 'a', '${key}', 'u/${key}', 'image/webp', 1, '${status}', '${ago(days)}', ${post}, ${attached})`;
const uploads = () => [
  `insert into feature_flag (key, enabled, "rolloutPercent", "updatedAt") values ('media-sweep', true, 100, now())`,
  user("a"),
  `insert into rmheet (id, "userId", content, "updatedAt", "deletedAt") values ('dead', 'a', 'x', now(), '${ago(91)}')`,
  `insert into rmheet (id, "userId", content, "updatedAt", "deletedAt") values ('binned', 'a', 'x', now(), '${ago(89)}')`,
  `insert into rmheet (id, "userId", content, "updatedAt", "imageUrls") values ('live', 'a', 'x', now(), '{u/rmharks/linked.webp}')`,
  media("1", "rmharks/a.webp", "PENDING", 2),
  media("2", "rmharks/b.webp", "ATTACHED", 100, "'dead'"),
  media("3", "rmharks/c.webp", "ATTACHED", 100, "null", q(ago(100))),
  media("4", "rmharks/kept.webp", "ATTACHED", 100),
  media("5", "rmharks/linked.webp", "PENDING", 2),
  media("6", "rmharks/post.webp", "ATTACHED", 100, "'binned'"),
  media("7", "rmharks/fresh.webp", "PENDING", 0),
  media("8", "card-sound/s.mp3", "PENDING", 2),
  media("9", "user-avatars/z.webp", "PENDING", 2),
  `insert into profile_plus ("userId", "pronunciationKey", "updatedAt") values ('a', 'profile-pronunciation/named.webm', now())`,
];

const fileTables = ["user", "rmheet", "Media", "profile_plus", "feature_flag", "deepseek_balance_snapshot"];
const { reset, snapshot } = compare({
  tables: fileTables,
  clocked: { deepseek_balance_snapshot: ["id", "createdAt", "hourBucket"] },
  seed: () => [...uploads(), ...balances()],
  register: async () => [
    (await import("@/lib/media/sweep-jobs.server")).registerMediaSweepCron as Register,
    (await import("@/lib/jobs/maintenance.server")).registerMaintenanceCrons as Register,
  ],
  jobs: [{ name: "ops.deepseek-balance", env: balanceEnv }],
});

describe.skipIf(!url)("upkeep jobs in Rust: files, and two runs at once", () => {
  afterAll(() => rmSync(store, { recursive: true, force: true }));

  it("asks for the balance as Node does", () => {
    expect(asked.list).toHaveLength(2);
    expect(new Set(asked.list)).toEqual(new Set(["GET /user/balance Bearer test-key"]));
  });

  async function node(register: (boss: never) => Promise<unknown>) {
    let handler!: (jobs: unknown[]) => Promise<unknown>;
    await register({
      createQueue: async () => undefined,
      schedule: async () => undefined,
      work: async (_name: string, ...args: unknown[]) => {
        handler = args.at(-1) as typeof handler;
      },
    } as never);
    vi.useFakeTimers({ toFake: ["Date"], now: NOW });
    try {
      await handler([]);
    } finally {
      vi.useRealTimers();
    }
  }

  it.each([
    ["media.sweep", async () => (await import("@/lib/media/sweep-jobs.server")).registerMediaSweepCron],
    ["media.clip-sweep", async () => (await import("@/lib/media/sweep-jobs.server")).registerClipSweepCron],
    ["research.pdf-prune", async () => (await import("@/lib/rmh-research/pdf-prune-jobs.server")).registerPdfPruneCron],
  ] as const)(
    "%s leaves the rows and files Node leaves",
    async (name, register) => {
      await reset();
      plant();
      const before = files();
      await node((await register()) as Register);
      const after = { rows: await snapshot(), files: files() };
      expect(after.files).not.toEqual(before);

      await reset();
      plant();
      await rust(["run", name, String(NOW.getTime())], { LOCAL_STORAGE_DIR: store });
      expect({ rows: await snapshot(), files: files() }).toEqual(after);
    },
    60_000,
  );

  it("refunds each contribution once when two runs meet", async () => {
    const refunds = async () =>
      (
        await client.query(
          `select "recipientId" || ' ' || amount as r from coin_transaction where "entityType" = 'pool' order by 1`,
        )
      ).rows.map((row: { r: string }) => row.r);
    await client.query(`truncate "user", coin_transaction, pool cascade`);
    for (const statement of maintenance().filter((s) => /into ("user"|user_profile |pool )|into pool_/.test(s)))
      await client.query(statement);
    await client.query(
      `insert into pool_contribution ("poolId", "userId", coins) select 'due', 'c', 1 from generate_series(1, 450)`,
    );
    await Promise.all(
      [1, 2].map(() => rust(["run", "platform.maintenance", String(NOW.getTime())])),
    );
    const paid = await refunds();
    expect(paid).toHaveLength(452);
    const { rows } = await client.query(
      `select (select sum(coins)::int from user_profile where "userId" = 'c') as c,
              (select "refundedAt" is not null from pool where id = 'due') as marked`,
    );
    expect(rows[0].marked).toBe(true);
    expect(rows[0].c - 450).toBeGreaterThan(0);
  }, 60_000);
});

// ── account.after-erasure ──
// Every table of the database is compared: the job may change the match records and nothing else.
const everyTable: string[] = [];
beforeAll(async () => {
  if (!url) return;
  const { rows } = await client.query(
    "select tablename from pg_tables where schemaname = 'public' order by 1",
  );
  everyTable.push(...rows.map((r: { tablename: string }) => r.tablename));
});

/** What `rmh-jobs` reads of the Vite build. This job reads none of it, but the cache is made with it. */
const build = `${store}-build.json`;
writeFileSync(
  build,
  JSON.stringify({
    api: {
      cosmetics: {}, announcements: { games: [], apps: [] }, postCard: "", tools: [], shortcuts: [],
      assistedGames: [], storyCard: "", articleAds: false, businesses: [], games: {}, releases: {}, mapGames: [],
      mapApps: [], officialBuilds: null, savedGames: [], achievements: [], cdn: "", faces: {}, shop: [],
      themes: { official: {}, fallback: null }, titles: {}, zones: {}, diacritics: [], notices: {},
    },
  }),
);

/** `me` is erased; `you` shares matches with them; `m2` is a match `me` is not in. */
const matches = () => {
  const entry = (userId: string, name: string, more: object = {}) => ({
    userId, userName: name, name, displayName: name, handle: name, avatarUrl: `https://a/${userId}`, score: 12.5, ...more,
  });
  const doc = JSON.stringify([
    entry("me", "Mia"),
    entry("you", "Yan"),
    { rounds: [{ actions: [entry("me", "Mia", { avatarUrl: null, big: 12345678901234568, name: 7 })] }], userId: "me" },
    { userId: "me", userName: "Deleted user", avatarUrl: { url: "x" }, nested: { userName: "kept" } },
    "Mia", 3, null,
  ]);
  const odd = JSON.stringify({ players: { userId: "me", name: "Mia", "2": 1.5e-7, "1": 1e21 } });
  return [
    user("me"),
    user("you"),
    ...["me", "you"].flatMap((id) => [
      `insert into rmhbox_profile (id, "userId", "updatedAt") values ('${id}', '${id}', '${ago(1)}')`,
      `insert into rmhtype_profile (id, "userId", "updatedAt") values ('${id}', '${id}', '${ago(1)}')`,
    ]),
    ...[["m1", "me", doc], ["m2", "you", doc], ["m3", "me", odd], ["m4", "me", null]].flatMap(([id, who, json]) => {
      const value = json === null ? "null" : q(json!);
      return [
        `insert into rmhbox_match (id, "minigameId", "lobbyId", "playerCount", "gameLog", results)
         values ('${id}', 'g', 'l', 2, ${value}, ${value === "null" ? "'[]'" : value})`,
        `insert into rmhbox_match_player (id, "matchId", "profileId", "userId", "userName", rank, score)
         values ('${id}', '${id}', '${who}', '${who}', 'n', 1, 1)`,
        `insert into rmhtype_match (id, "roomId", difficulty, "passageId", "passageLength", rounds, "playerCount", results)
         values ('${id}', 'r', 'd', 'p', 's', 1, 2, ${value === "null" ? "'{}'" : value})`,
        `insert into rmhtype_match_player (id, "matchId", "profileId", "userId", "userName", rank, wpm, accuracy, "timeMs", score)
         values ('${id}', '${id}', '${who}', '${who}', 'n', 1, 1, 1, 1, 1)`,
        `insert into altair_match (id, "lobbyId", "playerCount", results) values ('${id}', 'l', 2, ${value})`,
        `insert into altair_match_player (id, "matchId", "userId", "userName", "classId", slot)
         values ('${id}', '${id}', '${who}', 'n', 'c', 0)`,
      ];
    }),
  ];
};

compare({
  tables: everyTable,
  seed: matches,
  register: async (): Promise<Register[]> => [
    (await import("@/lib/account/after-erasure-jobs.server")).registerAfterErasureWorker,
  ],
  jobs: [{ name: "account.after-erasure", env: { WEB_RS_BUILD: build }, data: { userId: "me" } }],
});

// ── ops.db-census ──
/** The catalogue `rmh-jobs` carries. `UPDATE_RUST_CATALOGUE=1` rewrites it from `lib/catalog`. */
const catalogueFile = join(__dirname, "../../../web-rs/crates/jobs/src/upkeep/catalogue.json");

describe("the census catalogue of rmh-jobs", () => {
  it("is lib/catalog", async () => {
    const { apps, games } = await import("@/lib/catalog");
    const { isTrackableTitle } = await import("@/lib/games/route-match");
    const now = [
      ...games.map((g) => ({ id: g.id, title: g.title, kind: "game", href: g.href })),
      ...apps.map((a) => ({ id: a.id, title: a.title, kind: "app", href: a.href })),
    ].map((e) => ({ ...e, tracked: isTrackableTitle(e.id) }));
    if (process.env.UPDATE_RUST_CATALOGUE) writeFileSync(catalogueFile, `${JSON.stringify(now, null, 1)}\n`);
    expect(JSON.parse(readFileSync(catalogueFile, "utf8"))).toEqual(now);
  });
});

describe.skipIf(!url)("the census in Rust, beside Node", () => {
  it("stores the month Node stores, once", async () => {
    const { apps, games } = await import("@/lib/catalog");
    const [first, second] = [games[0]!.id, apps[0]!.id];
    await client.query(`truncate "user", game_playtime_day, game_playtime, history_entry, db_census_snapshot cascade`);
    for (const statement of [
      user("a"), user("b"),
      ...["a", "b"].map((who) => `insert into game_playtime_day ("userId", "gameId", day) values ('${who}', '${first}', current_date)`),
      `insert into game_playtime_day ("userId", "gameId", day) values ('a', 'retired', current_date - 29)`,
      `insert into game_playtime_day ("userId", "gameId", day) values ('b', '${second}', current_date - 30)`,
      `insert into game_playtime ("userId", "gameId", "lastHeartbeatAt", "lastPlayedAt") values ('a', '${first}', '${ago(1)}', '${ago(1)}')`,
      `insert into history_entry (id, "userId", "entityType", "entityId", "updatedAt") values ('h1', 'a', 'tube_video', 'v', '${ago(2)}')`,
      `insert into history_entry (id, "userId", "entityType", "entityId", "updatedAt") values ('h2', 'b', 'game', '${second}', '${ago(40)}')`,
      // A table over the size that is read whole, so that both ways of reading a newest row are used.
      `insert into history_entry (id, "userId", "entityType", "entityId", "updatedAt")
       select 'x' || i, 'a', 'song', repeat('s', 100) || i, '${ago(3)}' from generate_series(1, 8000) i`,
      "select pg_stat_force_next_flush()",
    ])
      await client.query(statement);
    await client.query("analyze");
    await new Promise((done) => setTimeout(done, 1500));

    const read = async () => {
      const { rows } = await client.query(`select month, "takenAt"::text, source, data from db_census_snapshot`);
      for (const row of rows) {
        for (const table of row.data.tables) {
          delete table.indexScans; // the census's own reads count
          delete table.lastAutoanalyze;
          if (table.table === "db_census_snapshot")
            for (const key of ["liveRows", "inserts", "updates", "deletes", "bytes", "lastAnalyze"]) delete table[key];
        }
      }
      return rows;
    };
    let handler: (() => Promise<void>) | undefined;
    const { registerCensusCron } = await import("@/lib/admin/census.server");
    await registerCensusCron({
      createQueue: async () => {},
      schedule: async () => {},
      work: async (_: string, run: () => Promise<void>) => void (handler = run),
    } as never);
    vi.useFakeTimers({ toFake: ["Date"], now: NOW });
    try {
      await handler!();
    } finally {
      vi.useRealTimers();
    }
    const node = await read();
    expect(node).toHaveLength(1);
    expect(node[0].data.products[0]).toMatchObject({ id: first, actives: 2 });

    await client.query("delete from db_census_snapshot");
    await rust(["run", "ops.db-census", String(NOW.getTime())]);
    expect(await read()).toEqual(node);
    const before = await client.query(`select xmin::text from db_census_snapshot`);
    await rust(["run", "ops.db-census", String(NOW.getTime())]);
    expect((await client.query(`select xmin::text from db_census_snapshot`)).rows).toEqual(before.rows);
  }, 120_000);
});

describe.skipIf(!url)("the caches account.after-erasure drops", () => {
  it("asks Redis for what Node asks", async () => {
    const port = 6500 + (process.pid % 400);
    const server = spawn("redis-server", ["--port", String(port), "--save", "", "--appendonly", "no"], { stdio: "ignore" });
    const REDIS_URL = `redis://127.0.0.1:${port}`;
    const { default: Redis } = await import("ioredis");
    const redis = new Redis(REDIS_URL, { maxRetriesPerRequest: null });
    redis.on("error", () => {});
    try {
      await redis.ping(); // queued until the server is up
      const monitor = await redis.monitor();
      const seen: string[] = [];
      monitor.on("monitor", (_: string, args: string[]) => {
        const [command, key, value] = [args[0]!.toUpperCase(), args[1]!, args[2]!];
        if (["DEL", "UNLINK", "INCRBY", "PEXPIRE"].includes(command)) seen.push(`${command} ${key} ${value ?? ""}`.trim());
        if (command === "PUBLISH" && key === "cache:invalidate") seen.push(`${command} ${JSON.parse(value).key}`);
      });
      const quiet = () => new Promise((done) => setTimeout(done, 1000));
      const asked = () => seen.splice(0).sort();

      vi.resetModules();
      vi.stubEnv("REDIS_URL", REDIS_URL);
      const { handleAfterErasureJob } = await import("@/lib/account/after-erasure-jobs.server");
      // The first run connects; what is compared is the second.
      await handleAfterErasureJob({ data: { userId: "me" } });
      await quiet();
      await redis.flushall();
      await quiet();
      seen.length = 0;
      vi.useFakeTimers({ toFake: ["Date"], now: NOW });
      try {
        await handleAfterErasureJob({ data: { userId: "me" } });
      } finally {
        vi.useRealTimers();
        vi.unstubAllEnvs();
      }
      await quiet();
      const node = asked();
      expect(node.length).toBeGreaterThan(5);
      await redis.flushall();
      await quiet();
      seen.length = 0;
      await rust(["run", "account.after-erasure", String(NOW.getTime()), '{"userId":"me"}'], { REDIS_URL, WEB_RS_BUILD: build });
      await quiet();
      expect(asked()).toEqual(node);
      monitor.disconnect();
    } finally {
      redis.disconnect();
      server.kill();
    }
  }, 60_000);
});
