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
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { NOTICE_TEMPLATES } from "@/lib/notifications/notice-keys";
import { NAMES } from "@/server/jobs/rust-names/content";
import { ago, DAY, NOW, jobsDatabase } from "./jobs-harness";

vi.mock("@/lib/push/send.server", async (original) => ({
  ...(await original<typeof import("@/lib/push/send.server")>()),
  sendPushToUser: async () => undefined,
}));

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
    }) as Record<string, [number, string]>,
);

vi.mock("@/lib/ssrf-guard.server", async (original) => {
  const real = await original<typeof import("@/lib/ssrf-guard.server")>();
  return {
    ...real,
    safeFetch: async (url: string, options: never) => {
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
    },
  }),
);

let server: Server;
const env: Record<string, string> = { WEB_RS_BUILD: build };
beforeAll(async () => {
  server = createServer((req, res) => {
    const [status, body] = pages[req.url!.slice(1)] ?? [404, ""];
    res.writeHead(status, { "content-type": "text/html" }).end(body);
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  env.WEB_RS_RELME_FAKE = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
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
];

const clocked = {
  // Ids that each side makes, and moments that Node sets from its stopped clock and Rust leaves to the database.
  notification: ["id", "createdAt"],
  keyword_alert_hit: ["createdAt"],
  daily_digest_snapshot: ["createdAt"],
  doctrine_sahur_session: ["id", "activatedAt"],
  doctrine_reputation_ledger: ["id", "createdAt"],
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
  return [
    registerLifecycleCrons,
    registerDiscoveryJobs,
    registerDoctrineJobs,
    registerCommunityCrons,
    registerProfileLinkReverifyCron,
  ];
};

describe("the names", () => {
  it("are those compared here", () => {
    expect(NAMES).toHaveLength(9);
  });
});

compare({
  tables: TABLES,
  seed,
  register,
  clocked,
  jobs: NAMES.map((name) => ({
    name,
    env,
    ...(name === "discovery.post-created" ? { data: { postId: "p1" } } : {}),
  })),
});

describe.skipIf(!url)("content jobs run twice at once", () => {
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
