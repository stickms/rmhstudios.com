/**
 * `bulk.run` (web-rs/crates/jobs/src/content/bulk.rs) beside the Node handler, one operation of each kind, and two
 * runs of one operation at once. How to run it: ./jobs-harness.ts.
 */
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PgBoss } from "pg-boss";
import { beforeAll, describe, expect, it, vi } from "vitest";
import { NOTICE_TEMPLATES } from "@/lib/notifications/notice-keys";
import { ago, DAY, NOW, jobsDatabase } from "./jobs-harness";

// What Node sends on after an unfollow is compared below, as the jobs Rust sends.
vi.mock("@/lib/social/engagement-effects.server", async (original) => ({
  ...(await original<
    typeof import("@/lib/social/engagement-effects.server")
  >()),
  enqueueProgression: async () => undefined,
}));

const { url, client, rust, compare } = jobsDatabase("content_bulk");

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
const env = { WEB_RS_BUILD: build };

const at = (days: number) => `'${ago(days)}'`;

/** An operation by kind, and the filter it was made with. */
const OPERATIONS: Record<string, [string, object]> = {
  posts: ["delete-posts", { olderThanDays: 5, maxLikes: 3 }],
  tagged: ["delete-posts", { tag: "Tag", onlyReplies: true }],
  comments: ["delete-comments", { before: ago(5) + "Z", onlyReplies: true }],
  unfollow: ["unfollow", { olderThanDays: 5 }],
  history: ["clear-history", { olderThanDays: 5 }],
  bookmarks: ["clear-bookmarks", {}],
  unlike: ["unlike-posts", { olderThanDays: 5 }],
  reposts: ["delete-reposts", {}],
};

function seed(): string[] {
  const post = (
    id: string,
    who: string,
    days: number,
    likes: number,
    extra = "null,null",
  ) =>
    `insert into rmheet(id,"userId",content,"likeCount","repostCount","createdAt","updatedAt","communityId","threadRootId") values ('${id}','${who}','x',${likes},3,${at(days)},${at(days)},${extra})`;
  return [
    ...["a", "b", "c"].map(
      (id) =>
        `insert into "user"(id,name,"postCount","followerCount","followingCount","updatedAt") values ('${id}','N${id}',9,4,4,${at(1)})`,
    ),
    `insert into community(id,slug,name,"postCount","createdById") values ('c1','one','One',3,'a')`,
    post("p1", "a", 9, 0, "'c1',null"),
    post("p2", "a", 9, 8),
    post("p3", "a", 1, 0),
    post("p4", "a", 2, 9, "null,'p1'"),
    post("t1", "b", 9, 5),
    post("t2", "b", 9, 0),
    `insert into hashtag(id,tag,"postCount","updatedAt") values ('h1','tag',3,${at(1)})`,
    `insert into post_hashtag(id,"hashtagId","rmheetId") values ('ph1','h1','p1'),('ph4','h1','p4')`,
    `insert into rmheet_comment(id,"rmheetId","userId",content,"createdAt","updatedAt","parentId") values
      ('k1','t1','a','x',${at(9)},${at(9)},null),('k2','t1','a','x',${at(9)},${at(9)},'k1'),('k3','t1','a','x',${at(1)},${at(1)},'k1'),('k4','t1','b','x',${at(9)},${at(9)},'k1')`,
    `insert into follow(id,"followerId","followingId","createdAt") values ('f1','a','b',${at(9)}),('f2','a','c',${at(1)}),('f3','b','a',${at(9)})`,
    `insert into history_entry(id,"userId","entityType","entityId","updatedAt") values ('y1','a','x','1',${at(9)}),('y2','a','x','2',${at(1)}),('y3','b','x','1',${at(9)})`,
    `insert into saved_item(id,"userId","entityType","entityId") values ('s1','a','rmhark','t1'),('s2','a','song','t2'),('s3','b','rmhark','t1')`,
    `insert into rmheet_like(id,"rmheetId","userId","createdAt") values ('l1','t1','a',${at(9)}),('l2','t2','a',${at(1)}),('l3','t1','b',${at(9)})`,
    `insert into rmheet_repost(id,"rmheetId","userId","createdAt") values ('r1','t1','a',${at(9)}),('r2','t2','a',${at(1)}),('r3','t1','c',${at(9)})`,
    `insert into notification(id,"userId","actorId",type,"entityType","entityId",read) values
      ('n1','b','a','LIKE','rmhark','t1',false),('n2','b','a','REPOST','rmhark','t1',false),('n3','b','a','FOLLOW','user','a',false),('n4','b','a','LIKE','rmhark','t2',true),('n5','b','c','LIKE','rmhark','t1',false)`,
    ...Object.entries(OPERATIONS).map(
      ([id, [kind, filter]]) =>
        `insert into bulk_operation(id,"userId",kind,filter,total,"createdAt") values ('${id}','a','${kind}','${JSON.stringify(filter)}',9,${at(0)})`,
    ),
  ];
}

const TABLES = [
  "user",
  "community",
  "rmheet",
  "hashtag",
  "post_hashtag",
  "rmheet_comment",
  "follow",
  "follow_event",
  "history_entry",
  "saved_item",
  "sync_tombstone",
  "rmheet_like",
  "rmheet_repost",
  "notification",
  "bulk_operation",
];

beforeAll(async () => {
  if (!url) return;
  const boss = new PgBoss({ connectionString: url });
  await boss.start();
  await boss.createQueue("engagement.progression");
  await boss.stop({ graceful: false });
}, 120_000);

compare({
  tables: TABLES,
  seed,
  register: async () => {
    const { registerBulkWorker } = await import("@/lib/bulk/queue.server");
    return [registerBulkWorker];
  },
  clocked: {
    bulk_operation: ["heartbeatAt", "claimedAt", "finishedAt"],
    follow_event: ["id", "createdAt"],
    sync_tombstone: ["id"],
  },
  jobs: Object.keys(OPERATIONS).map((operationId) => ({
    name: "bulk.run",
    env,
    data: { operationId },
  })),
});

describe.skipIf(!url)("a bulk operation run twice at once", () => {
  it("removes and counts each thing once", async () => {
    await client.query(
      `truncate ${TABLES.map((t) => `"${t}"`).join(",")} restart identity cascade`,
    );
    await client.query("delete from pgboss.job");
    for (const statement of seed()) await client.query(statement);
    const later = String(NOW.getTime() + DAY / 1000);
    for (const operationId of ["unfollow", "unlike", "posts"])
      await Promise.all(
        [1, 2].map(() =>
          rust(
            ["run", "bulk.run", later, JSON.stringify({ operationId })],
            env,
          ),
        ),
      );
    const rows = async (sql: string) => (await client.query(sql)).rows;
    expect(
      await rows(
        `select id, status, processed from bulk_operation where id in ('unfollow','unlike','posts') order by id`,
      ),
    ).toEqual(
      ["posts", "unfollow", "unlike"].map((id) => ({
        id,
        status: "DONE",
        processed: 1,
      })),
    );
    expect(
      await rows(`select "followerCount" as n from "user" where id = 'b'`),
    ).toEqual([{ n: 3 }]);
    expect(
      await rows(`select "likeCount" as n from rmheet where id = 't1'`),
    ).toEqual([{ n: 4 }]);
    expect(
      await rows(
        `select data, retry_limit, retry_delay, expire_seconds from pgboss.job`,
      ),
    ).toEqual([
      {
        data: {
          actorId: "a",
          webhook: { event: "follow.deleted", data: { followingId: "b" } },
        },
        retry_limit: 2,
        retry_delay: 10,
        expire_seconds: 300,
      },
    ]);
  }, 60_000);
});
