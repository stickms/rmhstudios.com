/**
 * The writes of the feed that pay, notify or earn: `endpoints/social_writes.rs`, `poll_vote.rs`, `unlocks.rs`,
 * `build_comment_add.rs`.
 */
import Redis from "ioredis";
import { PgBoss } from "pg-boss";
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";
import { ago, people, put } from "./rows";

const at = ({ ids }: World, name: string) => `${ids.member}-fw-${name}`;
/** An option's id: the column holds thirty characters. */
const opt = ({ ids }: World, name: string) => `${ids.member.slice(-12)}-${name}`;
const readers = ({ ids }: World) => [
  ids.member,
  ids.other,
  ids.admin,
  ids.banned,
];
/** Members of these cases alone. */
const AUTHORS = ["author", "blocker", "pal1", "pal2"];
const authors = (world: World) => AUTHORS.map((name) => at(world, name));

const POSTS = [
  "plain",
  "private",
  "followers",
  "warned",
  "had",
  "paid",
  "dear",
  "gone",
  "mine",
];
const POLLS = ["single", "multi", "quiz", "ranked", "over", "hidden"];
const posts = (world: World) =>
  [...POSTS, ...POLLS].map((name) => at(world, name));
const BUILDS = ["open", "private", "locked", "paid", "dear", "free"];
const builds = (world: World) => BUILDS.map((name) => at(world, `b-${name}`));
const THEMES = ["sale", "dear", "draft", "gift", "mine"];
const themes = (world: World) => THEMES.map((name) => at(world, `t-${name}`));

const redis = process.env.REDIS_URL
  ? new Redis(process.env.REDIS_URL, { lazyConnect: true })
  : null;

async function seed(world: World) {
  const { db, ids } = world;
  const author = at(world, "author");
  // The queue of `enqueueProgression`, which both servers then write to and nobody here reads.
  const boss = new PgBoss({
    connectionString: process.env.DATABASE_URL!,
    schema: process.env.PGBOSS_SCHEMA || "pgboss",
    supervise: false,
    schedule: false,
  });
  await boss.start();
  await boss.createQueue("engagement.progression");
  await boss.stop();

  await people(
    db,
    AUTHORS.map((name) => ({
      id: at(world, name),
      name: `Wired ${name} "&" 👍`,
      username: at(world, name).slice(-30),
      handle: at(world, name).slice(-30).toLowerCase(),
    })),
  );
  await put(
    db,
    "user_profile",
    [...authors(world), ...readers(world)].map((user) => ({
      id: user,
      userId: user,
      updatedAt: new Date(),
    })),
  );
  const post = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(world, name),
    userId: author,
    content: `Post ${name} with "quotes" 👍 ${"long ".repeat(40)}`,
    createdAt: ago(1, "day").toISOString(),
    updatedAt: ago(1, "day").toISOString(),
    ...more,
  });
  await insert(db, "rmheet", [
    post("plain"),
    post("private", { audience: "PRIVATE" }),
    post("followers", { audience: "FOLLOWERS" }),
    post("warned", { contentWarning: "  Spoilers  " }),
    post("had"),
    post("paid", { unlockPrice: 5 }),
    post("dear", { unlockPrice: 5000 }),
    post("gone", { deletedAt: ago(1, "hour").toISOString() }),
    post("mine", { userId: ids.member, unlockPrice: 5 }),
    ...POLLS.map((name) =>
      post(name, name === "hidden" ? { audience: "PRIVATE" } : {}),
    ),
  ]);
  const later = new Date(Date.now() + 86_400_000).toISOString();
  await insert(
    db,
    "rmheet_poll",
    POLLS.map((name) => ({
      id: at(world, `poll-${name}`),
      rmheetId: at(world, name),
      question: `Which? ${name}`,
      multiSelect: name === "multi",
      ranked: name === "ranked",
      closesAt:
        name === "over"
          ? ago(1, "hour").toISOString()
          : name === "ranked"
            ? later
            : null,
      correctOptionId: name === "quiz" ? opt(world, "o-quiz-1") : null,
      explanation: name === "quiz" ? 'Because "so"' : null,
    })),
  );
  await insert(
    db,
    "rmheet_poll_option",
    POLLS.flatMap((name) =>
      [0, 1, 2].map((n) => ({
        id: opt(world, `o-${name}-${n}`),
        pollId: at(world, `poll-${name}`),
        text: `Option ${n}`,
        position: n,
      })),
    ),
  );
  await put(db, "user_block", [
    {
      id: at(world, "block"),
      blockerId: at(world, "blocker"),
      blockedId: ids.member,
    },
  ]);
  const build = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(world, `b-${name}`),
    userId: author,
    slug: at(world, `slug-${name}`).toLowerCase(),
    title: `Build ${name}`,
    description: "A build",
    readme: `# ${name}`,
    repoUrl: `https://github.com/x/${name}`,
    createdAt: ago(1, "day").toISOString(),
    updatedAt: ago(1, "day").toISOString(),
    ...more,
  });
  await insert(db, "user_build", [
    build("open"),
    build("private", { visibility: "PRIVATE", price: 5 }),
    build("locked", { commentsLocked: true }),
    build("paid", { price: 7 }),
    build("dear", { price: 5000 }),
    build("free", { price: 0 }),
  ]);
  await insert(db, "build_comment", [
    {
      id: at(world, "parent"),
      buildId: at(world, "b-open"),
      userId: at(world, "pal1"),
      content: "first",
      createdAt: ago(1, "hour").toISOString(),
      updatedAt: ago(1, "hour").toISOString(),
    },
  ]);
  const theme = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(world, `t-${name}`),
    authorId: author,
    name: `Theme ${name} "👍"`,
    tokens: {},
    status: "PUBLISHED",
    priceCoins: 9,
    createdAt: ago(1, "day").toISOString(),
    updatedAt: ago(1, "day").toISOString(),
    ...more,
  });
  await insert(db, "user_theme", [
    theme("sale"),
    theme("dear", { priceCoins: 5000 }),
    theme("draft", { status: "DRAFT" }),
    theme("gift", { priceCoins: null }),
    theme("mine", { authorId: ids.member }),
  ]);
  return {};
}

/** Puts back all that any of these writes leaves. */
async function reset(world: World) {
  const { db } = world;
  const acting = readers(world);
  const all = [...acting, ...authors(world)];
  const mine = posts(world);
  const run = (text: string, values: unknown[] = []) => db.query(text, values);
  await run(
    `delete from pgboss.job where name = 'engagement.progression' and data->>'actorId' = any($1)`,
    [all],
  );
  await run(
    `delete from notification where "userId" = any($1) and "actorId" = any($1) and "entityId" = any($2)`,
    [all, [...all, ...mine, ...builds(world)]],
  );
  await run(`delete from rmheet_like where "rmheetId" = any($1)`, [mine]);
  await run(`delete from rmheet_repost where "rmheetId" = any($1)`, [mine]);
  await run(`delete from saved_item where "entityId" = any($1)`, [mine]);
  await run(`delete from sync_tombstone where "entityId" = any($1)`, [mine]);
  await run(`delete from post_unlock where "rmheetId" = any($1)`, [mine]);
  await run(`delete from build_unlock where "buildId" = any($1)`, [
    builds(world),
  ]);
  await run(`delete from user_inventory where "itemId" = any($1)`, [
    themes(world).map((id) => `user:${id}`),
  ]);
  await run(`delete from coin_transaction where "entityId" = any($1)`, [
    [...mine, ...builds(world), ...themes(world)],
  ]);
  // Edges to these members, and those a server itself made to `member`: what other domains seeded stays.
  await run(`delete from follow where "followingId" = any($1)`, [
    authors(world),
  ]);
  await run(
    `delete from follow where "followingId" = $1 and id ~ '^c[0-9a-z]{24}$'`,
    [world.ids.member],
  );
  await run(`delete from follow_event where "followingId" = any($1)`, [
    [...authors(world), world.ids.member],
  ]);
  await run(
    `delete from rmheet_poll_vote where "optionId" in (select o.id from rmheet_poll_option o
      join rmheet_poll p on p.id = o."pollId" where p."rmheetId" = any($1))`,
    [mine],
  );
  await run(
    `update rmheet_poll_option set "voteCount" = 0 where "pollId" in
      (select id from rmheet_poll where "rmheetId" = any($1))`,
    [mine],
  );
  await run(
    `delete from build_comment where "buildId" = any($1) and id <> $2`,
    [builds(world), at(world, "parent")],
  );
  await run(`update user_build set "commentCount" = 0 where id = any($1)`, [
    builds(world),
  ]);
  await run(`update user_theme set sales = 0 where id = any($1)`, [
    themes(world),
  ]);
  await run(
    `update rmheet set "likeCount" = 0, "repostCount" = 0 where id = any($1)`,
    [mine],
  );
  // The counts as they are with what is put back below.
  await run(
    `update "user" set "followerCount" = 5, "followingCount" = 5 where id = any($1)`,
    [all],
  );
  await run(
    `update user_profile set coins = 100, xp = 0 where "userId" = any($1)`,
    [all],
  );
  await run(`delete from user_quest where "userId" = any($1)`, [acting]);
  await run(`delete from user_season_progress where "userId" = any($1)`, [
    acting,
  ]);
  await run(
    `delete from user_achievement where "userId" = any($1) and ("achievementId" like 'social.%' or "achievementId" = 'creator.first_sale')`,
    [all],
  );
  // What social XP has been paid for is remembered in Redis.
  for (const key of (await redis?.keys("rl:social-xp*")) ?? [])
    await redis!.del(key);

  // Every reader likes, reposts and saved `had`, follows `pal2` and has voted on the second multiple choice.
  for (const user of acting) {
    const own = `${user}-fw`;
    await put(db, "rmheet_like", [
      { id: `${own}-like`, rmheetId: at(world, "had"), userId: user },
    ]);
    await put(db, "rmheet_repost", [
      { id: `${own}-repost`, rmheetId: at(world, "had"), userId: user },
    ]);
    await put(db, "saved_item", [
      {
        id: `${own}-saved`,
        userId: user,
        entityType: "rmhark",
        entityId: at(world, "had"),
      },
    ]);
    await put(db, "follow", [
      { id: `${own}-follow`, followerId: user, followingId: at(world, "pal2") },
    ]);
    await put(db, "rmheet_poll_vote", [
      { id: `${own}-vote`, optionId: opt(world, "o-multi-2"), userId: user },
    ]);
    await insert(db, "follow_event", [
      {
        followerId: user,
        followingId: at(world, "pal1"),
        kind: "unfollow",
        createdAt: ago(1, "minute").toISOString(),
      },
    ]);
    const notice = (name: string, more: Record<string, unknown>) => ({
      id: `${own}-n-${name}`,
      userId: user,
      actorId: at(world, "author"),
      createdAt: ago(1, "hour"),
      ...more,
    });
    await put(db, "notification", [
      notice("mention", {
        type: "MENTION",
        entityType: "rmhark",
        entityId: at(world, "plain"),
      }),
      notice("follow", {
        type: "FOLLOW",
        entityType: "user",
        entityId: at(world, "author"),
      }),
      notice("read", {
        type: "LIKE",
        entityType: "rmhark",
        entityId: at(world, "plain"),
        read: true,
      }),
    ]);
  }
  await run(
    `update rmheet set "likeCount" = 4, "repostCount" = 4 where id = $1`,
    [at(world, "had")],
  );
  await run(`update rmheet_poll_option set "voteCount" = 4 where id = $1`, [
    opt(world, "o-multi-2"),
  ]);
}

const rows: Case["rows"] = (world) => {
  const values = [[...readers(world), ...authors(world)]];
  const mine = [posts(world)];
  const built = [builds(world)];
  return [
    {
      text: `select data::text, retry_limit, retry_delay, retry_backoff, expire_seconds, policy, state::text from pgboss.job
        where name = 'engagement.progression' and data->>'actorId' = any($1) order by data::text`,
      values,
    },
    {
      text: `select "userId", "actorId", type::text, "entityType", "entityId", preview, "previewKey",
          "previewParams"::text, link, read from notification where "userId" = any($1)
        order by "userId", "actorId", type, "entityType", "entityId", read`,
      values,
    },
    {
      text: `select id, "likeCount", "repostCount" from rmheet where id = any($1) order by id`,
      values: mine,
    },
    {
      text: `select "rmheetId", "userId" from rmheet_like where "rmheetId" = any($1) order by 1, 2`,
      values: mine,
    },
    {
      text: `select "rmheetId", "userId" from rmheet_repost where "rmheetId" = any($1) order by 1, 2`,
      values: mine,
    },
    {
      text: `select "userId", "entityType", "entityId", "folderId" from saved_item where "entityId" = any($1) order by 1, 3`,
      values: mine,
    },
    {
      text: `select "userId", kind, "entityId" from sync_tombstone where "entityId" = any($1) order by 1, 3`,
      values: mine,
    },
    {
      text: `select v."optionId", v."userId", v.rank from rmheet_poll_vote v join rmheet_poll_option o on o.id = v."optionId"
        join rmheet_poll p on p.id = o."pollId" where p."rmheetId" = any($1) order by 1, 2`,
      values: mine,
    },
    {
      text: `select o.id, o."voteCount" from rmheet_poll_option o join rmheet_poll p on p.id = o."pollId"
        where p."rmheetId" = any($1) order by o.id`,
      values: mine,
    },
    {
      text: `select "followerId", "followingId" from follow where "followingId" = any($1) order by 1, 2`,
      values: [[...authors(world), world.ids.member]],
    },
    {
      text: `select "followerId", "followingId", kind from follow_event where "followingId" = any($1) order by 1, 2, 3`,
      values: [[...authors(world), world.ids.member]],
    },
    {
      text: `select id, "followerCount", "followingCount" from "user" where id = any($1) order by id`,
      values,
    },
    {
      text: `select "userId", coins, xp from user_profile where "userId" = any($1) order by 1`,
      values,
    },
    {
      text: `select "senderId", "recipientId", amount, type::text, note, "entityType", "entityId", "idempotencyKey"
        from coin_transaction where "entityId" = any($1) order by 7, 1, 2, 4`,
      values: [[...posts(world), ...builds(world), ...themes(world)]],
    },
    {
      text: `select "userId", "rmheetId", "pricePaid" from post_unlock where "rmheetId" = any($1) order by 1, 2`,
      values: mine,
    },
    {
      text: `select "userId", "buildId", "pricePaid" from build_unlock where "buildId" = any($1) order by 1, 2`,
      values: built,
    },
    {
      text: `select "userId", "itemId", kind::text from user_inventory where "itemId" = any($1) order by 1, 2`,
      values: [themes(world).map((id) => `user:${id}`)],
    },
    {
      text: `select id, sales from user_theme where id = any($1) order by id`,
      values: [themes(world)],
    },
    {
      text: `select "buildId", "userId", content, "parentId" from build_comment where "buildId" = any($1) order by 1, 2, 3`,
      values: built,
    },
    {
      text: `select id, "commentCount" from user_build where id = any($1) order by id`,
      values: built,
    },
    {
      text: `select "userId", "questId", "periodKey", progress, completed from user_quest where "userId" = any($1) order by 1, 2`,
      values,
    },
    {
      text: `select "userId", "achievementId", progress, "unlockedAt" is not null as unlocked from user_achievement
        where "userId" = any($1) and ("achievementId" like 'social.%' or "achievementId" = 'creator.first_sale') order by 1, 2`,
      values,
    },
  ];
};

const write = { before: reset, rows };

const onPosts = (action: string) => (world: World) =>
  [
    "plain",
    "had",
    "private",
    "followers",
    "warned",
    "gone",
    "mine",
    "nope",
  ].map(
    (name) =>
      `/api/rmharks/${name === "nope" ? name : at(world, name)}/${action}`,
  );

const vote = (names: string[]) => (world: World) =>
  names.map((name) => `/api/rmharks/${at(world, name)}/vote`);

export const feedWired: Domain = {
  name: "feed_wired",
  seed,
  cases: [
    {
      endpoint: "POST /api/rmharks/$id/like",
      paths: onPosts("like"),
      ...write,
    },
    {
      endpoint: "POST /api/rmharks/$id/repost",
      paths: onPosts("repost"),
      ...write,
    },
    {
      endpoint: "POST /api/rmharks/$id/bookmark",
      paths: onPosts("bookmark"),
      ...write,
    },
    {
      endpoint: "POST /api/profile/$id/follow",
      paths: (world) => [
        `/api/profile/${at(world, "author")}/follow`,
        `/api/profile/${at(world, "author").toLowerCase()}/follow`,
        `/api/profile/${at(world, "pal2")}/follow`,
        `/api/profile/${at(world, "blocker")}/follow`,
        `/api/profile/${world.ids.member}/follow`,
        "/api/profile/nobody-at-all/follow",
      ],
      ...write,
    },
    {
      endpoint: "POST /api/follows/bulk-unfollow",
      paths: ["/api/follows/bulk-unfollow"],
      bodies: (world) => [
        {
          followingIds: [
            at(world, "pal2"),
            ` ${at(world, "pal2")} `,
            at(world, "pal1"),
            " ",
          ],
        },
        { followingIds: [] },
        { followingIds: ["x".repeat(65)] },
        { followingIds: Array.from({ length: 201 }, (_, n) => `n${n}`) },
        {},
      ],
      ...write,
    },
    {
      endpoint: "POST /api/follows/undo",
      paths: ["/api/follows/undo"],
      bodies: (world) => [
        { followingId: at(world, "pal1") },
        { followingId: at(world, "pal2") },
        { followingId: at(world, "author") },
        { followingId: world.ids.member },
        { followingId: "" },
        {},
      ],
      ...write,
    },
    {
      endpoint: "POST /api/push/action",
      paths: ["/api/push/action"],
      bodies: (world) => {
        const n = (name: string) => `${world.ids.member}-fw-n-${name}`;
        return [
          { nid: n("mention"), action: "like" },
          { nid: n("follow"), action: "follow-back" },
          { nid: n("mention"), action: "mark-read" },
          { nid: n("read"), action: "mark-read" },
          { nid: n("read"), action: "like" },
          { nid: n("mention"), action: "follow-back" },
          { nid: "nope", action: "like" },
          { nid: n("mention"), action: "other" },
          {},
        ];
      },
      ...write,
    },
    {
      endpoint: "POST /api/rmharks/$id/vote",
      paths: vote(["single", "multi", "quiz", "over", "hidden"]),
      bodies: (world) => [
        { optionId: opt(world, "o-single-0") },
        { optionId: opt(world, "o-multi-2") },
        { optionId: opt(world, "o-multi-0") },
        { optionId: opt(world, "o-quiz-0") },
        { optionId: opt(world, "o-quiz-1") },
        { optionId: opt(world, "o-over-0") },
        { optionId: opt(world, "o-hidden-0") },
        { optionId: "nope" },
        { optionId: 7 },
        { ranking: [opt(world, "o-single-0")] },
        "7",
        {},
      ],
      readers: ["nobody", "member", "admin", "banned"],
      ...write,
    },
    {
      endpoint: "POST /api/rmharks/$id/vote",
      paths: vote(["ranked", "single"]),
      bodies: (world) => {
        const o = (n: number) => opt(world, `o-ranked-${n}`);
        return [
          { ranking: [o(2), o(0), o(1)] },
          { ranking: [o(1)] },
          { ranking: [o(1), o(1)] },
          { ranking: ["nope"] },
          { ranking: [] },
          { ranking: [o(0)], more: true },
          { ranking: "x" },
          { optionId: o(0) },
        ];
      },
      readers: ["nobody", "member", "banned"],
      ...write,
    },
    {
      endpoint: "POST /api/rmharks/$id/unlock",
      paths: (world) =>
        ["paid", "dear", "plain", "mine", "private", "gone", "nope"].map(
          (name) => `/api/rmharks/${at(world, name)}/unlock`,
        ),
      ...write,
    },
    {
      endpoint: "POST /api/user-builds/$id/unlock",
      paths: (world) => [
        ...["paid", "dear", "free", "private", "nope"].map(
          (name) => `/api/user-builds/${at(world, `b-${name}`)}/unlock`,
        ),
        `/api/user-builds/${at(world, "slug-paid").toLowerCase()}/unlock`,
      ],
      bodies: [
        { expectedPrice: 7 },
        { expectedPrice: 5000 },
        { expectedPrice: 0 },
        { expectedPrice: -1 },
        {},
        "{",
      ],
      ...write,
    },
    {
      endpoint: "POST /api/themes/$id/buy",
      paths: (world) =>
        [...THEMES, "nope"].map(
          (name) => `/api/themes/${at(world, `t-${name}`)}/buy`,
        ),
      bodies: [
        { expectedPrice: 9 },
        { expectedPrice: 5000 },
        { expectedPrice: 0 },
        { expectedPrice: "9" },
        {},
      ],
      ...write,
    },
    {
      endpoint: "POST /api/user-builds/$id/comments",
      paths: (world) =>
        ["open", "private", "locked", "nope"].map(
          (name) => `/api/user-builds/${at(world, `b-${name}`)}/comments`,
        ),
      bodies: (world) => [
        { content: '  Nice "one" 👍\n\n  really  ' },
        { content: "reply", parentId: at(world, "parent") },
        { content: "reply", parentId: "nope" },
        { content: "" },
        { content: "👍".repeat(2001) },
        { content: "x", parentId: null },
      ],
      // The ids and the moments of the comment just made.
      unstable: ["id", "createdAt", "updatedAt"],
      ...write,
      before: async (world) => {
        await reset(world);
        await put(world.db, "watch", [
          {
            id: at(world, "w1"),
            userId: at(world, "pal1"),
            kind: "build",
            targetId: at(world, "b-open"),
            level: "all",
          },
          {
            id: at(world, "w2"),
            userId: at(world, "author"),
            kind: "build",
            targetId: at(world, "b-open"),
            level: "important",
          },
        ]);
      },
    },
  ],
};
