/** Who liked and reposted, likes and reposts of replies, folding one away, a post's numbers, stories and notes. */
import type { Case, Domain, Ids, World } from "./cases";
import { ago, put } from "./put";

const at = (ids: Ids, name: string) => `${ids.member}-en-${name}`;
const POSTS = ["mine", "theirs", "secret", "gone", "paid"];
const COMMENTS = ["c-mine", "c-theirs", "c-secret", "c-gone", "c-reply"];
const STORIES = ["followed", "subscribed", "other"];

async function reset({ db, ids }: World) {
  const comments = COMMENTS.map((name) => at(ids, name));
  const everyone = Object.values(ids);
  await db.query(
    `delete from rmheet_comment_like where "commentId" = any($1)`,
    [comments],
  );
  await db.query(
    `delete from rmheet_comment_repost where "commentId" = any($1)`,
    [comments],
  );
  for (const [n, comment] of ["c-mine", "c-secret"].entries()) {
    await db.query(
      `insert into rmheet_comment_like (id, "commentId", "userId", "createdAt") values ($1, $2, $3, '2026-01-01')`,
      [at(ids, `cl${n}`), at(ids, comment), ids.member],
    );
    await db.query(
      `insert into rmheet_comment_repost (id, "commentId", "userId", "createdAt") values ($1, $2, $3, '2026-01-01')`,
      [at(ids, `cr${n}`), at(ids, comment), ids.member],
    );
  }
  await db.query(
    `update rmheet_comment set "likeCount" = case when id = any($2) then 1 else 0 end, "hiddenAt" = null,
     "updatedAt" = '2020-01-01' where id = any($1)`,
    [comments, [at(ids, "c-mine"), at(ids, "c-secret")]],
  );
  await db.query(
    `update rmheet set "pinnedCommentId" = $2, "updatedAt" = '2020-01-01' where id = $1`,
    [at(ids, "mine"), at(ids, "c-mine")],
  );
  const stories = STORIES.map((name) => at(ids, name));
  await db.query(`delete from news_story_follow where "userId" = any($1)`, [
    everyone,
  ]);
  await db.query(
    `delete from reading_subscription where "userId" = any($1) and target = any($2)`,
    [everyone, stories],
  );
  // The admin's cases of stories begin with none at all.
  await db.query(
    `insert into news_story (id, slug, title, "updatedAt") select id, id, title, now() from (
       select unnest($1::text[]) as id, 'x' as title union all select $2 || n, 'x' from generate_series(1, 200) as n) as s
     on conflict do nothing`,
    [stories, at(ids, "many-")],
  );
  await db.query(
    `insert into news_story_follow ("storyId", "userId") values ($1, $2)`,
    [stories[0], ids.member],
  );
  await db.query(
    `insert into reading_subscription (id, "userId", kind, target) values ($1, $2, 'news_story', $3)`,
    [at(ids, "sub"), ids.member, stories[1]],
  );
  // One member follows as many stories as may be.
  await db.query(
    `insert into news_story_follow ("storyId", "userId") select $1 || n, $2 from generate_series(1, 200) as n`,
    [at(ids, "many-"), ids.other],
  );
}

const rows: Case["rows"] = ({ ids }) => {
  const comments = COMMENTS.map((name) => at(ids, name));
  return [
    {
      text: `select "commentId", "userId" from rmheet_comment_like where "commentId" = any($1) order by 1, 2`,
      values: [comments],
    },
    {
      text: `select "commentId", "userId" from rmheet_comment_repost where "commentId" = any($1) order by 1, 2`,
      values: [comments],
    },
    {
      text: `select id, "likeCount", "hiddenAt", "updatedAt" from rmheet_comment where id = any($1) order by id`,
      values: [comments],
    },
    {
      text: `select "pinnedCommentId", "updatedAt" from rmheet where id = $1`,
      values: [at(ids, "mine")],
    },
    {
      text: `select "storyId", "userId" from news_story_follow where "userId" = any($1) order by 1, 2`,
      values: [Object.values(ids)],
    },
    {
      text: `select "userId", target from reading_subscription where "userId" = any($1) and target = any($2) order by 1, 2`,
      values: [Object.values(ids), STORIES.map((name) => at(ids, name))],
    },
  ];
};

function write(
  endpoint: string,
  paths: Case["paths"],
  bodies?: Case["bodies"],
): Case {
  return { endpoint, paths, bodies, rows, before: reset };
}

const posts =
  (tail: string, names = POSTS) =>
  ({ ids }: World) =>
    [...names.map((name) => at(ids, name)), "none"].map(
      (id) => `/api/rmharks/${id}/${tail}`,
    );
/** A reply asked under its own post and under another's, which changes nothing. */
const replies =
  (tail: string) =>
  ({ ids }: World) => [
    ...COMMENTS.map(
      (name) =>
        `/api/rmharks/${at(ids, "mine")}/comment/${at(ids, name)}/${tail}`,
    ),
    `/api/rmharks/${at(ids, "theirs")}/comment/${at(ids, "c-secret")}/${tail}`,
    `/api/rmharks/${at(ids, "mine")}/comment/none/${tail}`,
  ];
const stories = ({ ids }: World) =>
  [...STORIES.map((name) => at(ids, name)), "none"].map(
    (slug) => `/api/news/stories/${slug}/follow`,
  );

export const engagement: Domain = {
  name: "engagement",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    const updatedAt = new Date();
    const post = (
      name: string,
      userId: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(ids, name),
      userId,
      content: name,
      updatedAt,
      createdAt: ago(1),
      ...more,
    });
    await put(world, "rmheet", [
      post("mine", member, {
        viewCount: 7,
        likeCount: 2,
        commentCount: 3,
        repostCount: 1,
      }),
      post("theirs", other),
      post("secret", other, { audience: "PRIVATE" }),
      post("gone", member, { deletedAt: updatedAt }),
      post("paid", member, { unlockPrice: 5 }),
    ]);
    for (let n = 0; n < 60; n++) {
      const id = at(ids, `u${n}`);
      await put(world, "user", [{ id, name: `Liker ${n}`, updatedAt }]);
      for (const table of ["rmheet_like", "rmheet_repost"]) {
        await put(world, table, [
          {
            id: `${table}-${id}`,
            rmheetId: at(ids, "mine"),
            userId: id,
            createdAt: ago(n >> 1),
          },
        ]);
      }
    }
    await put(world, "post_unlock", [
      {
        id: at(ids, "un1"),
        rmheetId: at(ids, "paid"),
        userId: other,
        pricePaid: 5,
      },
      {
        id: at(ids, "un2"),
        rmheetId: at(ids, "paid"),
        userId: admin,
        pricePaid: 3,
      },
    ]);
    await put(world, "saved_item", [
      {
        id: at(ids, "sv"),
        userId: other,
        entityType: "rmhark",
        entityId: at(ids, "mine"),
      },
    ]);
    const comment = (
      name: string,
      on: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(ids, name),
      rmheetId: at(ids, on),
      userId: other,
      content: name,
      updatedAt,
      ...more,
    });
    await put(world, "rmheet_comment", [
      comment("c-mine", "mine"),
      comment("c-theirs", "theirs"),
      comment("c-secret", "secret"),
      comment("c-gone", "gone"),
      comment("c-reply", "mine", { parentId: at(ids, "c-mine") }),
    ]);
    await put(
      world,
      "news_story",
      STORIES.map((name) => ({
        id: at(ids, name),
        slug: at(ids, name),
        title: name,
        updatedAt,
      })),
    );
    await put(
      world,
      "news_story",
      Array.from({ length: 200 }, (_, n) => ({
        id: at(ids, `many-${n + 1}`),
        slug: at(ids, `many-${n + 1}`),
        title: "x",
        updatedAt,
      })),
    );
    await db.query(`delete from release_note where version like 'en-%'`);
    await put(
      world,
      "release_note",
      Array.from({ length: 55 }, (_, n) => ({
        id: at(ids, `rn${n}`),
        version: `en-${n}`,
        title: `Note "${n}"`,
        body: "Body\n<b>",
        publishedAt: n % 9 ? ago(n >> 1) : null,
      })),
    );
    return {};
  },
  cases: [
    { endpoint: "GET /api/rmharks/$id/like", paths: posts("like") },
    { endpoint: "GET /api/rmharks/$id/repost", paths: posts("repost") },
    { endpoint: "GET /api/rmharks/$id/insights", paths: posts("insights") },
    {
      endpoint: "GET /api/rmharks/$id/comment/$commentId/like",
      paths: replies("like"),
      before: reset,
    },
    {
      endpoint: "GET /api/rmharks/$id/comment/$commentId/repost",
      paths: replies("repost"),
      before: reset,
    },
    write("POST /api/rmharks/$id/comment/$commentId/like", replies("like")),
    write("POST /api/rmharks/$id/comment/$commentId/repost", replies("repost")),
    write("POST /api/rmharks/$id/comment/$commentId/hide", replies("hide"), [
      { hidden: true },
      { hidden: false },
      { hidden: 1 },
      {},
      "nonsense",
    ]),
    { endpoint: "GET /api/release-notes", paths: ["/api/release-notes"] },
    {
      endpoint: "GET /api/news/stories/$slug/follow",
      paths: stories,
      before: reset,
    },
    write("PUT /api/news/stories/$slug/follow", stories),
    write("DELETE /api/news/stories/$slug/follow", stories),
  ],
};
