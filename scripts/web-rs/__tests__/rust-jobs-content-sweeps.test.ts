/**
 * `moderation.sweep` (web-rs/crates/jobs/src/content/sweeps.rs) beside the Node handler: a removal that bans, one
 * folded into an unread notice, an undo, and two runs of one sweep at once. How to run it: ./jobs-harness.ts.
 */
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { NOTICE_TEMPLATES } from "@/lib/notifications/notice-keys";
import { ago, DAY, NOW, jobsDatabase } from "./jobs-harness";

const { url, client, rust, compare } = jobsDatabase("content_sweeps");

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
const removedAt = at(2);

function sweep(phase: string, strike: boolean, strikeId = "null"): string {
  return `insert into moderation_sweep(id,"subjectId","adminId","windowFrom","windowTo",reason,"withStrike","strikeId",status,phase,"removedCount","undoneById","queuedAt","createdAt")
    values ('s1','u','a',${at(20)},${at(0.5)},'Spam everywhere',${strike},${strikeId},'RUNNING','${phase}',3,'a',${at(1)},${at(1)})`;
}

function people(strikes: number): string[] {
  return [
    ...["u", "a", "v"].map(
      (id) =>
        `insert into "user"(id,name,"isAdmin","postCount","createdAt","updatedAt") values ('${id}','N${id}',${id === "a"},9,${at(99)},${at(9)})`,
    ),
    `insert into community(id,slug,name,"postCount","createdById") values ('c1','one','One',3,'v')`,
    `insert into session(id,"userId",token,"expiresAt","updatedAt") values ('x1','u','t1',${at(-9)},${at(1)}),('x2','v','t2',${at(-9)},${at(1)})`,
    ...Array.from(
      { length: strikes },
      (_, i) =>
        `insert into user_strike(id,"userId","adminId",reason,"createdAt") values ('old${i}','u','a','before',${at(30)})`,
    ),
  ];
}

/** `removed`: who removed it and when, as the columns are written. */
function post(
  id: string,
  days: number,
  removed = "null,null,false",
  content = "x",
  community = "null",
): string {
  return `insert into rmheet(id,"userId",content,"createdAt","updatedAt","deletedAt","deletedBy","deletedByAdmin","communityId","pinnedAt")
    values ('${id}','u','${content}',${at(days)},${at(days)},${removed},${community},${at(1)})`;
}

function reply(id: string, days: number, removed = "null,null,false"): string {
  return `insert into rmheet_comment(id,"rmheetId","userId",content,"createdAt","updatedAt","deletedAt","deletedBy","deletedByAdmin")
    values ('${id}','t','u','x',${at(days)},${at(days)},${removed})`;
}

const hashtags = `insert into hashtag(id,tag,"postCount","updatedAt") values ('h1','spam',3,${at(9)}),('h2','émoji_1',0,${at(9)})`;

function removal(strikes: number, extra: string[] = []): string[] {
  const moderated = `${removedAt},'moderator',true`;
  return [
    ...people(strikes),
    post("p1", 9, undefined, "buy #Spam now", "'c1'"),
    post("p2", 8, `${removedAt},'author',false`),
    post("p3", 40),
    post("p4", 7),
    // Left `pending` by a runner that died: one it had removed, one it had not.
    post("p5", 6, `${at(0.2)},'moderator',true`),
    post("p6", 5),
    `insert into rmheet(id,"userId",content,"createdAt","updatedAt","pinnedCommentId") values ('t','v','x',${at(30)},${at(30)},'k1')`,
    reply("k1", 4),
    reply("k2", 3, moderated),
    hashtags,
    `insert into post_hashtag(id,"hashtagId","rmheetId") values ('ph1','h1','p1')`,
    sweep("remove", true),
    `insert into moderation_sweep_item("sweepId","entityType","entityId","removedAt",undone)
       values ('s1','rmhark','p5',${at(0.3)},'pending'),('s1','rmhark','p6',${at(0.3)},'pending')`,
    ...extra,
  ];
}

function undo(): string[] {
  const mine = `${removedAt},'moderator',true`;
  return [
    ...people(2),
    `update "user" set "bannedUntil" = ${at(-3)}, "banReason" = 'Reached 3 strikes' where id = 'u'`,
    `insert into user_strike(id,"userId","adminId",reason,"entityType","entityId") values ('k','u','a','r','moderation-sweep','s1')`,
    post("p1", 9, mine, "buy #Spam and #Émoji_1 #2024 #spam", "'c1'"),
    post("p2", 8, `${at(1)},'moderator',true`),
    post("p3", 7, mine),
    `insert into rmheet(id,"userId",content,"createdAt","updatedAt") values ('t','v','x',${at(30)},${at(30)})`,
    reply("k1", 4, mine),
    reply("k2", 3, `${removedAt},'author',false`),
    hashtags,
    sweep("undo", true, "'k'"),
    ...[
      ["rmhark", "p1"],
      ["rmhark", "p2"],
      ["rmhark", "p3"],
      ["comment", "k1"],
      ["comment", "k2"],
    ].map(
      ([type, id]) =>
        `insert into moderation_sweep_item("sweepId","entityType","entityId","removedAt") values ('s1','${type}','${id}',${removedAt})`,
    ),
  ];
}

const TABLES = [
  "user",
  "session",
  "community",
  "rmheet",
  "rmheet_comment",
  "hashtag",
  "post_hashtag",
  "moderation_sweep",
  "moderation_sweep_item",
  "user_strike",
  "admin_audit_log",
  "notification",
];

const SEEDS: Record<string, () => string[]> = {
  "a removal with a strike that bans": () => removal(2),
  "a removal folded into an unread notice": () =>
    removal(0, [
      `update moderation_sweep set "withStrike" = false`,
      `insert into notification(id,"userId",type,"entityType","entityId",preview,read,"createdAt")
         values ('n1','u','SYSTEM','moderation-sweep','s0','4 posts and replies were removed',false,'${ago(0, 60_000)}')`,
    ]),
  "an undo": undo,
};

let seed: () => string[] = undo;
const { reset, snapshot } = compare({
  tables: TABLES,
  seed: () => seed(),
  register: async () => [],
  jobs: [],
});

/** Without the ids each side makes up, and the moments each takes from its own clock. */
async function left(): Promise<Record<string, string[]>> {
  const made: Record<string, string[]> = {
    user_strike: ["id"],
    admin_audit_log: ["id"],
    notification: ["id"],
    post_hashtag: ["id"],
    moderation_sweep: ["strikeId"],
  };
  const out = await snapshot();
  // A ban ends seven days after each side's own moment: compared to the second.
  out.user = out.user!.map((row) =>
    row.replace(/("bannedUntil":"[^".]+)\.\d+/, "$1"),
  );
  for (const [table, rows] of Object.entries(out)) {
    out[table] = rows
      .map((row) =>
        JSON.stringify(
          Object.fromEntries(
            Object.entries(JSON.parse(row) as Record<string, unknown>).filter(
              ([key, value]) => {
                if (made[table]?.includes(key)) return false;
                if (typeof value !== "string") return true;
                const since =
                  Date.parse(`${value.replace(/(Z|\+00:00)$/, "")}Z`) -
                  NOW.getTime();
                return !(since >= 0 && since < DAY / 2);
              },
            ),
          ),
        ),
      )
      .sort();
  }
  return out;
}

const data = JSON.stringify({ sweepId: "s1" });
const run = () => rust(["run", "moderation.sweep", String(NOW.getTime()), data], env);
const rows = async (sql: string) => (await client.query(sql)).rows;

describe.skipIf(!url)("a spam sweep in Rust, beside Node", () => {
  it.each(Object.keys(SEEDS))(
    "%s leaves what Node leaves",
    async (name) => {
      seed = SEEDS[name]!;
      const { registerSweepWorker } = await import(
        "@/lib/admin/sweeps-jobs.server"
      );
      let handler!: (jobs: unknown[]) => Promise<unknown>;
      await registerSweepWorker({
        createQueue: async () => undefined,
        work: async (_name: string, _options: unknown, work: typeof handler) => {
          handler = work;
        },
      } as never);
      await reset();
      const before = await left();
      vi.useFakeTimers({ toFake: ["Date"], now: NOW });
      try {
        await handler([{ id: "test", data: { sweepId: "s1" } }]);
      } finally {
        vi.useRealTimers();
      }
      const node = await left();
      expect(node).not.toEqual(before);

      await reset();
      await run();
      expect(await left()).toEqual(node);
    },
    60_000,
  );

  it("run twice at once strikes and tells once", async () => {
    seed = () => removal(2);
    await reset();
    await Promise.all([run(), run()]);
    expect(await rows(`select count(*)::int as n from user_strike`)).toEqual([
      { n: 3 },
    ]);
    expect(
      await rows(`select count(*)::int as n from notification`),
    ).toEqual([{ n: 1 }]);
    expect(
      await rows(`select status, "removedCount" from moderation_sweep`),
    ).toEqual([{ status: "DONE", removedCount: 5 }]);
    expect(await rows(`select "postCount" from community`)).toEqual([
      { postCount: 2 },
    ]);
  }, 60_000);
});
