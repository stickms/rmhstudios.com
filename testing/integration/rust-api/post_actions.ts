import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-pa-${name}`;

const POSTS = [
  "mine",
  "theirs",
  "private",
  "blocked",
  "gone",
  "closed",
  "doomed",
];
const REPLIES = [
  "on-mine",
  "below",
  "hidden",
  "removed",
  "on-theirs",
  "on-private",
];
const like = (world: World) => `${world.ids.member}-pa-`;

const paths = (world: World, tail: string) =>
  [
    ["mine", "on-mine"],
    ["mine", "below"],
    ["mine", "hidden"],
    ["theirs", "on-theirs"],
    ["private", "on-private"],
    // The post of the address is not the reply's.
    ["theirs", "on-mine"],
    ["mine", "nothing"],
  ].map(
    ([post, reply]) =>
      `/api/rmharks/${id(world, post!)}/comment/${id(world, reply!)}${tail}`,
  );

/** The replies, their likes and reposts, and the posts' pins, as they were seeded. */
async function restore(world: World) {
  const { db } = world;
  const mine = `${like(world)}%`;
  for (const table of [
    "rmheet_comment_like",
    "rmheet_comment_repost",
    "rmheet_comment_view",
  ])
    await db.query(`delete from ${table} where "commentId" like $1`, [mine]);
  await put(db, "rmheet_comment_like", [
    {
      id: id(world, "cl"),
      commentId: id(world, "below"),
      userId: world.ids.member,
      createdAt: ago(2, "day"),
    },
  ]);
  await put(db, "rmheet_comment_repost", [
    {
      id: id(world, "cr"),
      commentId: id(world, "below"),
      userId: world.ids.member,
      createdAt: ago(2, "day"),
    },
  ]);
  await db.query(
    `update rmheet_comment set "likeCount" = case when id = $2 then 1 else 0 end, "deletedAt" = case when id = $3 then 'epoch'::timestamp end,
      "deletedByAdmin" = false, "deletedBy" = null, "hiddenAt" = case when id = $4 then 'epoch'::timestamp end, "updatedAt" = 'epoch' where id like $1`,
    [mine, id(world, "below"), id(world, "removed"), id(world, "hidden")],
  );
  await db.query(
    `update rmheet set "pinnedCommentId" = case when id = $1 then $2 end where id like $3`,
    [id(world, "mine"), id(world, "on-mine"), mine],
  );
  await db.query(`delete from admin_audit_log where "targetId" like $1`, [
    mine,
  ]);
}

/** The post to delete, with its hashtag and everything that counts it. */
async function revive(world: World) {
  const { db, ids } = world;
  await db.query(
    `update rmheet set "deletedAt" = null, "deletedByAdmin" = false, "deletedBy" = null, "pinnedAt" = 'epoch' where id = $1`,
    [id(world, "doomed")],
  );
  await db.query(`update "user" set "postCount" = 5 where id = $1`, [
    ids.member,
  ]);
  await db.query(`update community set "postCount" = 3 where id = $1`, [
    `${ids.member}-open`,
  ]);
  await db.query(`update hashtag set "postCount" = 2 where id = $1`, [
    id(world, "tag"),
  ]);
  await put(db, "post_hashtag", [
    {
      id: id(world, "ph"),
      hashtagId: id(world, "tag"),
      rmheetId: id(world, "doomed"),
      createdAt: new Date(),
    },
  ]);
  await db.query(`delete from admin_audit_log where "targetId" = $1`, [
    id(world, "doomed"),
  ]);
}

const replyRows = (world: World) => {
  const values = [`${like(world)}%`];
  return [
    {
      text: `select id, "likeCount", "deletedAt" is not null as deleted, "deletedByAdmin", "deletedBy", "hiddenAt" is not null as hidden, "updatedAt" > 'epoch' as touched from rmheet_comment where id like $1 order by id`,
      values,
    },
    {
      text: `select id, "pinnedCommentId" from rmheet where id like $1 order by id`,
      values,
    },
    {
      text: `select "commentId", "userId" from rmheet_comment_like where "commentId" like $1 order by 1, 2`,
      values,
    },
    {
      text: `select "commentId", "userId" from rmheet_comment_repost where "commentId" like $1 order by 1, 2`,
      values,
    },
    {
      text: `select "commentId", "userId", "ipHash" from rmheet_comment_view where "commentId" like $1 order by 1, 2, 3`,
      values,
    },
    {
      text: `select action, "targetType", "targetId", detail from admin_audit_log where "targetId" like $1 order by 1, 3`,
      values,
    },
  ];
};

export const postActions: Domain = {
  name: "post_actions",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(db, [
      {
        id: at("fan"),
        name: 'Fan "É"',
        handle: `${at("fan").toLowerCase()}h`,
        isVerified: true,
      },
    ]);
    const post = (
      name: string,
      userId: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId,
      content: `Post ${name}`,
      createdAt: ago(3, "day"),
      updatedAt: new Date(),
      ...more,
    });
    await put(db, "rmheet", [
      post("mine", ids.member, {
        viewCount: 7,
        likeCount: 2,
        commentCount: 3,
        repostCount: 1,
        unlockPrice: 5,
      }),
      post("theirs", ids.other),
      post("private", ids.other, { audience: "PRIVATE" }),
      post("blocked", ids.banned),
      post("gone", ids.other, { deletedAt: new Date(0) }),
      post("closed", ids.other, { communityId: `${ids.member}-closed` }),
      post("doomed", ids.member, { communityId: `${ids.member}-open` }),
    ]);
    const reply = (
      name: string,
      on: string,
      userId: string,
      parent: string | null = null,
    ) => ({
      id: at(name),
      rmheetId: at(on),
      userId,
      parentId: parent && at(parent),
      content: `Reply ${name}`,
      createdAt: ago(2, "day"),
      updatedAt: new Date(0),
    });
    await put(db, "rmheet_comment", [
      reply("on-mine", "mine", ids.other),
      reply("below", "mine", ids.member, "on-mine"),
      reply("hidden", "mine", ids.other),
      reply("removed", "mine", ids.other),
      reply("on-theirs", "theirs", ids.member),
      reply("on-private", "private", ids.other),
    ]);
    for (const [table, extra] of [
      ["rmheet_like", "l"],
      ["rmheet_repost", "r"],
    ] as const)
      await put(db, table, [
        {
          id: at(`${extra}1`),
          rmheetId: at("mine"),
          userId: ids.other,
          createdAt: ago(1, "day"),
        },
        {
          id: at(`${extra}2`),
          rmheetId: at("mine"),
          userId: at("fan"),
          createdAt: ago(1, "hour"),
        },
      ]);
    await put(db, "saved_item", [
      {
        id: at("s"),
        userId: ids.other,
        entityType: "rmhark",
        entityId: at("mine"),
      },
    ]);
    await put(db, "post_unlock", [
      { id: at("u"), userId: ids.other, rmheetId: at("mine"), pricePaid: 5 },
    ]);
    await put(db, "hashtag", [
      {
        id: at("tag"),
        tag: at("tag").toLowerCase(),
        postCount: 2,
        updatedAt: new Date(),
      },
    ]);
    await restore(world);
    await revive(world);
    return {};
  },
  cases: [
    ...["like", "repost"].map((what) => ({
      endpoint: `GET /api/rmharks/$id/${what}`,
      paths: (world: World) =>
        [...POSTS, "nothing"].map(
          (post) => `/api/rmharks/${id(world, post)}/${what}`,
        ),
    })),
    ...["like", "repost"].map((what) => ({
      endpoint: `GET /api/rmharks/$id/comment/$commentId/${what}`,
      before: restore,
      paths: (world: World) => paths(world, `/${what}`),
    })),
    ...["like", "repost", "view"].map((what) => ({
      endpoint: `POST /api/rmharks/$id/comment/$commentId/${what}`,
      before: restore,
      paths: (world: World) => paths(world, `/${what}`),
      rows: replyRows,
    })),
    {
      endpoint: "POST /api/rmharks/$id/comment/$commentId/hide",
      before: restore,
      paths: (world) => paths(world, "/hide"),
      bodies: [{ hidden: true }, { hidden: false }, { hidden: "true" }, {}],
      rows: replyRows,
    },
    {
      endpoint: "DELETE /api/rmharks/$id/comment/$commentId",
      before: restore,
      paths: (world) => paths(world, ""),
      rows: replyRows,
    },
    {
      endpoint: "PUT /api/rmharks/$id/pin-reply",
      before: restore,
      paths: (world) =>
        ["mine", "theirs", "gone", "nothing"].map(
          (post) => `/api/rmharks/${id(world, post)}/pin-reply`,
        ),
      bodies: (world) => [
        ...[...REPLIES, "nothing"].map((reply) => ({
          commentId: id(world, reply),
        })),
        { commentId: "" },
        { commentId: "x".repeat(65) },
        {},
      ],
      rows: replyRows,
    },
    {
      endpoint: "DELETE /api/rmharks/$id/pin-reply",
      before: restore,
      paths: (world) =>
        ["mine", "theirs", "gone", "nothing"].map(
          (post) => `/api/rmharks/${id(world, post)}/pin-reply`,
        ),
      rows: replyRows,
    },
    {
      endpoint: "DELETE /api/rmharks/$id",
      before: revive,
      paths: (world) =>
        ["doomed", "gone", "nothing"].map(
          (post) => `/api/rmharks/${id(world, post)}`,
        ),
      rows: (world) => [
        {
          text: `select id, "deletedAt" is not null as deleted, "deletedByAdmin", "deletedBy", "pinnedAt" is not null as pinned from rmheet where id like $1 order by id`,
          values: [`${like(world)}%`],
        },
        {
          text: `select "postCount" from "user" where id = $1`,
          values: [world.ids.member],
        },
        {
          text: `select "postCount" from community where id = $1`,
          values: [`${world.ids.member}-open`],
        },
        {
          text: `select "postCount" from hashtag where id = $1`,
          values: [id(world, "tag")],
        },
        {
          text: `select "rmheetId" from post_hashtag where "hashtagId" = $1`,
          values: [id(world, "tag")],
        },
        {
          text: `select action, "targetType", "targetId", detail from admin_audit_log where "targetId" = $1`,
          values: [id(world, "doomed")],
        },
      ],
    },
    {
      endpoint: "GET /api/rmharks/$id/insights",
      paths: (world) =>
        ["mine", "theirs", "doomed", "nothing"].map(
          (post) => `/api/rmharks/${id(world, post)}/insights`,
        ),
    },
  ],
};
