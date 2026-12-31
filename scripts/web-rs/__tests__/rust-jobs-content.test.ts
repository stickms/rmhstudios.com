/**
 * The content queues of `rmh-jobs` (web-rs/crates/jobs/src/content.rs) beside the Node handlers. How to run it:
 * ./jobs-harness.ts. The pages of members' links are a local fake: Node's `safeFetch` to `https://fake.test/` is
 * replaced here, and the debug build of `rmh-jobs` is pointed at a server on this machine.
 */
import { mkdtempSync, writeFileSync } from "node:fs";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PgBoss } from "pg-boss";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { NOTICE_TEMPLATES } from "@/lib/notifications/notice-keys";
import { NAMES } from "@/server/jobs/rust-names/content";
import { ago, DAY, NOW, jobsDatabase } from "./jobs-harness";

vi.mock("@/lib/push/send.server", async (original) => ({
  ...(await original<typeof import("@/lib/push/send.server")>()),
  sendPushToUser: async () => undefined,
}));

/** What the archive says of a link: it kept `kept` and no other. */
const capture = vi.hoisted(
  () => (url: string) =>
    JSON.stringify(
      url.endsWith("/kept")
        ? {
            archived_snapshots: {
              closest: {
                available: true,
                status: "200",
                url: "http://web.archive.org/web/20200131093000/https://fake.test/kept",
                timestamp: "20200131093000",
              },
            },
          }
        : { archived_snapshots: {} },
    ),
);

/** The members' pages, by path: a status and a body. */
const pages = vi.hoisted(
  () =>
    ({
      me: [
        200,
        '<a rel="me nofollow" href="https://rmhstudios.com/u/ha">x</a>',
      ],
      not: [
        200,
        '<!-- <a rel="me" href="https://rmhstudios.com/u/ha"> --><a rel="me" href="https://rmhstudios.com/u/hax">',
      ],
      down: [503, ""],
      alive: [200, "ok"],
      odd: [500, ""],
      once: [404, ""],
      twice: [410, ""],
      kept: [404, ""],
    }) as Record<string, [number, string]>,
);

vi.mock("@/lib/ssrf-guard.server", async (original) => {
  const real = await original<typeof import("@/lib/ssrf-guard.server")>();
  return {
    ...real,
    safeFetch: async (url: string, options: never) => {
      const wayback = "https://archive.org/wayback/available?url=";
      if (url.startsWith(wayback))
        return new Response(
          capture(decodeURIComponent(url.slice(wayback.length))),
        );
      if (!url.startsWith("https://fake.test/"))
        return real.safeFetch(url, options);
      const [status, body] = pages[url.slice("https://fake.test/".length)]!;
      return new Response(body, {
        status,
        headers: { "content-type": "text/html" },
      });
    },
  };
});

const { url, client, rust, compare } = jobsDatabase("content");

/** What `rmh-jobs` reads of the Vite build: the notices, the rest empty. */
const build = join(mkdtempSync(join(tmpdir(), "rmh-jobs-")), "web-rs.json");
writeFileSync(
  build,
  JSON.stringify({
    api: {
      cosmetics: {},
      announcements: { games: [], apps: [] },
      postCard: "",
      tools: [],
      shortcuts: [],
      assistedGames: [],
      storyCard: "",
      articleAds: false,
      businesses: [],
      games: {},
      releases: {},
      mapGames: [],
      mapApps: [],
      officialBuilds: null,
      savedGames: [],
      achievements: [],
      cdn: "",
      faces: {},
      shop: [],
      themes: { official: {}, fallback: null },
      titles: {},
      zones: {},
      diacritics: [],
      notices: NOTICE_TEMPLATES,
      progress: {
        quests: [],
        arcade: [],
        scoreRules: [],
        achievementGames: {},
        assistHonoured: {},
        seasonEpoch: 0,
        seasonMs: 1,
      },
    },
  }),
);

let server: Server;
const env: Record<string, string> = { WEB_RS_BUILD: build };
beforeAll(async () => {
  server = createServer((req, res) => {
    const asked = new URL(req.url!, "http://x");
    const [status, body] =
      asked.pathname === "/wayback"
        ? [200, capture(asked.searchParams.get("url")!)]
        : (pages[asked.pathname.slice(1)] ?? [404, ""]);
    res.writeHead(status, { "content-type": "text/html" }).end(body);
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  env.WEB_RS_RELME_FAKE = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  env.WEB_RS_RESCUE_FAKE = env.WEB_RS_RELME_FAKE;
});
afterAll(() => {
  server.close();
});

const at = (days: number, ms = 0) => `'${ago(days, ms)}'`;

/** A day of this month `years` ago, at noon. */
const then = (years: number) => {
  const day = new Date(NOW);
  day.setUTCFullYear(day.getUTCFullYear() - years);
  day.setUTCHours(0, 0, 1, 0);
  return `'${day.toISOString().slice(0, -1)}'`;
};

const post = (
  id: string,
  who: string,
  content: string,
  when: string,
  extra: Record<string, string> = {},
) => {
  const columns = {
    id: `'${id}'`,
    userId: `'${who}'`,
    content: `'${content}'`,
    createdAt: when,
    updatedAt: when,
    ...extra,
  };
  return `insert into rmheet(${Object.keys(columns).map((c) => `"${c}"`)}) values (${Object.values(columns)})`;
};

function seed(): string[] {
  const users = ["a", "b", "c", "d", "e"];
  // The session opens where it is 3 o'clock: an offset is given so that it is, whenever this runs.
  const off = (3 - NOW.getUTCHours() + 24) % 24;
  const offset =
    off <= 14
      ? `+${String(off).padStart(2, "0")}:00`
      : `-${String(24 - off).padStart(2, "0")}:00`;
  return [
    ...users.map(
      (id) =>
        `insert into "user"(id,name,handle,"postCount","doctrineTimezone","updatedAt") values ('${id}',${id === "b" ? "null" : `'N${id}'`},${id === "e" ? "null" : `'h${id}'`},5,'${id === "a" ? offset : id === "b" ? "Nowhere/None" : "Etc/UTC"}',${at(1)})`,
    ),
    `insert into user_profile(id,"userId","hideCountsOnMine","mutedWords","updatedAt") values ('pb','b',true,'{}',${at(1)})`,
    `insert into user_profile(id,"userId","mutedWords","updatedAt") values ('pd','d','{"quux"}',${at(1)})`,
    `insert into community(id,slug,name,"postCount","starThreshold","isPrivate","createdById") values ('c1','one','One',3,2,false,'a'),('c2','two','Two',0,5,true,'a')`,

    post("p1", "a", "Slice-it  café and quux #tag", at(0, 60_000), {
      likeCount: "4",
      communityId: "'c1'",
      pinnedAt: at(0),
    }),
    post("p2", "b", "  hello\n\nworld from b ", at(0, 120_000), {
      likeCount: "3",
    }),
    post("p3", "a", "warned", at(0, 180_000), {
      likeCount: "2",
      contentWarning: "'eyes'",
    }),
    post("p4", "a", "old", at(90)),
    post("p5", "a", "old pinned", at(90), { pinnedAt: at(1) }),
    post("p6", "a", "old kept", at(90)),
    post("p7", "a", "old saved", at(90)),
    post("p8", "c", "years ago", then(1), { likeCount: "1" }),
    post("p9", "c", "longer ago", then(3), { likeCount: "9" }),
    post("p10", "d", "two years", then(2)),

    `insert into hashtag(id,tag,"postCount","updatedAt") values ('h1','tag',3,${at(1)}),('h2','other',1,${at(1)})`,
    `insert into post_hashtag(id,"hashtagId","rmheetId") values ('ph1','h1','p1'),('ph2','h1','p4')`,
    `insert into post_lifecycle("postId","userId","expiresAt","keepForever") values ('p1','a',${at(0, 1000)},false),('p2','b',${at(-3)},false),('p3','b',${at(1)},false),('p6','a',null,true)`,
    `insert into saved_item(id,"userId","entityType","entityId") values ('s1','a','rmhark','p7')`,
    `insert into post_auto_delete("userId",months,"lastRunAt","updatedAt") values ('a',2,null,${at(3)}),('c',1,${at(0, 1000)},${at(3)})`,

    `insert into memories_opt_in("userId","lastDay") values ('c',null),('d','2000-01-01'),('a',null)`,
    `insert into keyword_alert_hit("userId","rmheetId","createdAt") values ('a','p2',${at(31)}),('a','p3',${at(29)})`,

    `insert into custom_feed(id,"ownerId",kind,name,query,anchor,notify,"updatedAt") values
      ('f1','b','alert','x','"slice it" cafe','slice',true,${at(1)}),
      ('f2','c','alert','x','#tag -nothing','tag',true,${at(1)}),
      ('f3','d','alert','x','slice','slice',true,${at(1)}),
      ('f4','e','alert','x','slice -café','slice',true,${at(1)}),
      ('f5','a','alert','x','slice','slice',true,${at(1)})`,
    `insert into watch(id,"userId",kind,"targetId",level) values ('w1','b','community','c1','all'),('w2','c','community','c1','important'),('w3','d','community','c1','all'),('w4','e','community','c1','all'),('w5','a','community','c1','all')`,
    `insert into community_member(id,"communityId","userId",role) values ('m1','c1','a','MOD')`,
    `insert into user_block(id,"blockerId","blockedId") values ('ub1','d','a')`,

    `insert into user_build(id,"userId",slug,title,description,visibility,"publishedAt","updatedAt") values ('ub','b','bee','Bee','d','PUBLIC',${at(0, 1000)},${at(1)})`,
    `insert into library_document(id,slug,title,"pdfKey","createdAt") values ('ld','doc','Doc','k',${at(0, 1000)})`,
    `insert into news_article(id,slug,title,date,description,content,category,"sourceTitle","sourceUrl","sourcePublisher","createdAt","updatedAt") values ('n1','new','News','d','d','c','tech','t','u','Pub',${at(1, 1000)},${at(1)})`,

    `insert into doctrine_reputation(id,"userId","totalXp","lastActiveAt") values ('r1','a',101,${at(8)}),('r2','b',1,${at(30)}),('r3','c',50,${at(1)}),('r4','d',40,${at(9)})`,
    `insert into doctrine_reputation_ledger(id,"reputationId",action,"xpDelta",reason) values ('l1','r4','WEEKLY_DECAY',-1,'x')`,

    `insert into community_star_post("postId","communityId","starCount","updatedAt") values ('p1','c1',2,${at(1)}),('p2','c1',3,${at(1)}),('p4','c1',1,${at(1)})`,
    `insert into community_challenge(id,"communityId","createdById",title,prompt,"submitEndsAt","voteEndsAt") values ('h1','c1','a','t','p',${at(2)},${at(1)})`,
    `insert into community_challenge_entry(id,"challengeId","postId","userId") values ('e1','h1','p2','b')`,
    `update community_challenge set "winnerEntryId" = 'e1' where id = 'h1'`,
    `insert into community_contributor_score("communityId","userId",score,"updatedAt") values ('c1','e',9,${at(2)})`,

    ...["me", "not", "down"].map(
      (page, i) =>
        `insert into profile_link(id,"userId",url,position,"verifiedAt","lastCheckedAt") values ('k${i}','a','https://fake.test/${page}',${i},${at(20)},${at(8, i)})`,
    ),
    ...rescueRows(),
    ...blogRows(),
    ...reclaimRows(),
  ];
}

function rescueRows(): string[] {
  const link = (
    key: string,
    url: string,
    fails: number,
    due: string,
    seen = at(1),
    status = "ok",
  ) =>
    `insert into link_check("urlKey",url,status,"failCount","nextCheckAt","lastSeenAt","archiveUrl") values ('${key}','${url}','${status}',${fails},${due},${seen},${key === "back" ? "'https://web.archive.org/old'" : "null"})`;
  const fake = "https://fake.test/";
  return [
    link("back", `${fake}alive`, 2, at(1), at(1), "archived"),
    link("odd", `${fake}odd`, 1, at(1)),
    link("once", `${fake}once`, 0, at(1)),
    link("twice", `${fake}twice`, 1, at(1)),
    link("kept", `${fake}kept`, 1, at(1)),
    link("private", "http://127.0.0.1/x", 0, at(1)),
    link("later", `${fake}once`, 0, at(-1)),
    link("blocked", `${fake}once`, 0, at(1), at(1), "blocked"),
    link("unseen", `${fake}alive`, 0, at(-1), at(91)),
  ];
}

function blogRows(): string[] {
  const log = (
    id: string,
    status: string,
    publish: string,
    extra = "false,false,'rmh-studios',''",
  ) =>
    `insert into blog_post(id,slug,title,description,content,status,"publishAt","publishedAt",announcement,"newsroomOnly",business,date,"updatedAt") values ('${id}','${id}','t','d','c','${status}',${publish},null,${extra},${at(3)})`;
  return [
    log("due", "scheduled", at(0, 1000)),
    log("told", "scheduled", at(1), "true,true,'rmh-pmc','2026-01-01'"),
    log("not-yet", "scheduled", at(-1)),
    log("draft", "draft", at(1)),
    `insert into blog_announcement_seen("userId","postId") values ('a','told'),('a','not-yet')`,
  ];
}

/** Runs whose lease ran out: one counted, one out of reclaims, one nobody took for a day, one alive. */
function reclaimRows(): string[] {
  const runs: [string, number, string, string, string][] = [
    ["counted", 0, at(0, 600_000), at(0, 600_000), at(0, 600_000)],
    ["spent", 5, at(0, 600_000), at(0, 600_000), at(2)],
    ["unclaimed", 0, "null", "null", at(2)],
    ["waiting", 1, "null", "null", at(0, 3_600_000)],
    ["alive", 0, at(0, 1000), at(0, 1000), at(1)],
  ];
  return [
    ...runs.map(
      ([id, reclaims, claimed, beat, made]) =>
        `insert into bulk_operation(id,"userId",kind,filter,status,reclaims,"claimedAt","heartbeatAt","createdAt") values ('${id}','a','unfollow','{}','RUNNING',${reclaims},${claimed},${beat},${made})`,
    ),
    ...runs.map(
      ([id, reclaims, claimed, beat, made]) =>
        `insert into moderation_sweep(id,"subjectId","adminId","windowFrom","windowTo",reason,status,reclaims,"claimedAt","heartbeatAt","createdAt","queuedAt") values ('${id}','b','a',${at(3)},${at(1)},'r','RUNNING',${reclaims},${claimed},${beat},${made},${made})`,
    ),
    `insert into moderation_sweep_item("sweepId","entityType","entityId",undone,"removedAt") values ('spent','post','x',null,${at(1)}),('spent','post','y','pending',${at(1)}),('spent','post','z','restored',${at(1)})`,
  ];
}

const TABLES = [
  "user",
  "user_profile",
  "community",
  "community_member",
  "rmheet",
  "hashtag",
  "post_hashtag",
  "post_lifecycle",
  "post_auto_delete",
  "saved_item",
  "memories_opt_in",
  "keyword_alert_hit",
  "custom_feed",
  "watch",
  "user_block",
  "user_build",
  "library_document",
  "news_article",
  "daily_digest_snapshot",
  "notification",
  "doctrine_reputation",
  "doctrine_reputation_ledger",
  "doctrine_sahur_session",
  "community_star_post",
  "community_challenge",
  "community_challenge_entry",
  "community_contributor_score",
  "profile_link",
  "link_check",
  "blog_post",
  "blog_post_revision",
  "blog_announcement_seen",
  "bulk_operation",
  "moderation_sweep",
  "moderation_sweep_item",
];

const clocked = {
  // Ids that each side makes, and moments that Node sets from its stopped clock and Rust leaves to the database.
  notification: ["id", "createdAt"],
  keyword_alert_hit: ["createdAt"],
  daily_digest_snapshot: ["createdAt"],
  doctrine_sahur_session: ["id", "activatedAt"],
  doctrine_reputation_ledger: ["id", "createdAt"],
  blog_post: ["id", "createdAt"],
  blog_post_revision: ["postId", "createdAt"],
};

const register = async () => {
  const { registerLifecycleCrons } =
    await import("@/lib/posts-plus/lifecycle.server");
  const { registerDiscoveryJobs } = await import("@/lib/discovery/jobs.server");
  const { registerDoctrineJobs } =
    await import("@features/doctrine/engine/jobs.server");
  const { registerCommunityCrons } =
    await import("@/lib/communities/jobs.server");
  const { registerProfileLinkReverifyCron } =
    await import("@/lib/profile-links/jobs.server");
  const { registerLinkRescueCron } =
    await import("@/lib/posts-plus/link-rescue.server");
  const { registerBlogPublicationJobs } =
    await import("@/lib/blog/publication-jobs.server");
  const { registerBulkReclaimCron } = await import("@/lib/bulk/queue.server");
  const { registerSweepReclaimCron } =
    await import("@/lib/admin/sweeps-jobs.server");
  return [
    registerLinkRescueCron,
    registerBlogPublicationJobs,
    registerBulkReclaimCron,
    registerSweepReclaimCron,
    registerLifecycleCrons,
    registerDiscoveryJobs,
    registerDoctrineJobs,
    registerCommunityCrons,
    registerProfileLinkReverifyCron,
  ];
};

describe("the names", () => {
  it("are those compared here", () => {
    expect(NAMES).toHaveLength(14);
  });

  it("queued-logs.json is the list of lib/blog/queued-logs.ts", async () => {
    const { QUEUED_LOGS } = await import("@/lib/blog/queued-logs");
    await expect(
      `${JSON.stringify(QUEUED_LOGS, null, 2)}\n`,
    ).toMatchFileSnapshot(
      "../../../web-rs/crates/jobs/src/content/queued-logs.json",
    );
  });
});

// The two queues the reclaim sweeps send to: this database has no pg-boss of its own.
beforeAll(async () => {
  if (!url) return;
  const boss = new PgBoss({ connectionString: url });
  await boss.start();
  for (const queue of ["bulk.run", "moderation.sweep"])
    await boss.createQueue(queue, { policy: "short" });
  await boss.stop({ graceful: false });
}, 120_000);

compare({
  tables: TABLES,
  seed,
  register,
  clocked,
  // `bulk.run` takes an operation: ./rust-jobs-content-bulk.test.ts.
  jobs: NAMES.filter((name) => name !== "bulk.run").map((name) => ({
    name,
    env,
    ...(name === "discovery.post-created" ? { data: { postId: "p1" } } : {}),
  })),
});

describe.skipIf(!url)("content jobs run twice at once", () => {
  it("counts a dead run once and queues it once, as Node sends it", async () => {
    await client.query(
      `truncate ${TABLES.map((t) => `"${t}"`).join(",")} restart identity cascade`,
    );
    await client.query("delete from pgboss.job");
    for (const statement of seed()) await client.query(statement);
    for (const name of ["bulk.reclaim", "moderation.sweep-reclaim"])
      await Promise.all(
        [1, 2].map(() => rust(["run", name, String(NOW.getTime())], env)),
      );
    const counted = await client.query(
      `select reclaims from bulk_operation where id = 'counted' union all select reclaims from moderation_sweep where id = 'counted'`,
    );
    expect(counted.rows).toEqual([{ reclaims: 1 }, { reclaims: 1 }]);
    const sent = await client.query(
      `select name, data, singleton_key, retry_limit, retry_delay, expire_seconds from pgboss.job order by name, singleton_key`,
    );
    const job = (name: string, field: string, prefix: string, id: string) => ({
      name,
      data: { [field]: id },
      singleton_key: `${prefix}:${id}`,
      retry_limit: 3,
      retry_delay: 30,
      expire_seconds: 3600,
    });
    expect(sent.rows).toEqual(
      ["counted", "waiting"]
        .map((id) => job("bulk.run", "operationId", "bulk-run", id))
        .concat(
          ["counted", "waiting"].map((id) =>
            job("moderation.sweep", "sweepId", "sweep-run", id),
          ),
        ),
    );
  }, 60_000);

  it("counts a post out once and tells of a day once", async () => {
    await client.query(
      `truncate ${TABLES.map((t) => `"${t}"`).join(",")} restart identity cascade`,
    );
    for (const statement of seed()) await client.query(statement);
    for (const name of [
      "posts.expire",
      "discovery.daily",
      "doctrine.reputation-decay",
    ]) {
      await Promise.all(
        [1, 2].map(() =>
          rust(["run", name, String(NOW.getTime() + DAY * 0)], env),
        ),
      );
    }
    const one = async (sql: string) => (await client.query(sql)).rows[0].v;
    expect(
      await one(`select "postCount" as v from "user" where id = 'a'`),
    ).toBe(4);
    expect(
      await one(
        `select count(*)::int as v from notification where "entityType" = 'memory'`,
      ),
    ).toBe(2);
    expect(
      await one(
        `select "totalXp" as v from doctrine_reputation where id = 'r1'`,
      ),
    ).toBe(95);
  }, 60_000);
});
