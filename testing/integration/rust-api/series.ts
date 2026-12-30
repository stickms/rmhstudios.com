import type { Domain, World } from "./cases";
import { ago, put } from "./put";

const at = ({ ids }: World, name: string) => `${ids.member}-se-${name}`;

/** `s` is the member's, with parts of every kind; `t` somebody else's; the writes get their rows back. */
async function restore(world: World) {
  const { db, ids } = world;
  const id = (name: string) => at(world, name);
  const mine = `${ids.member}-se-%`;
  await db.query(
    `delete from post_series where id like $1 or title like 'Made %'`,
    [mine],
  );
  const series = (name: string, userId: string, more = {}) => ({
    id: id(name),
    userId,
    title: `Series ${name}`,
    createdAt: ago(3),
    updatedAt: ago(2, name.length),
    ...more,
  });
  await put(world, "post_series", [
    series("s", ids.member, {
      description: 'About "it" é',
      postCount: 5,
      followCount: 1,
    }),
    series("t", ids.other, { postCount: 1, followCount: 1 }),
    series("empty", ids.member, { followCount: 0 }),
  ]);
  const posts = ["p1", "p2", "p3", "gone", "over", "free", "followers"];
  for (const [n, name] of posts.entries()) {
    await db.query(
      `insert into rmheet (id, "userId", content, "createdAt", "updatedAt") values ($1, $2, $3, $4, $4)
       on conflict (id) do nothing`,
      [id(name), ids.member, `Part ${name}`, ago(n === 5 ? 1 : 30, n)],
    );
    await db.query(
      `update rmheet set "seriesId" = null, "deletedAt" = $2, "expiresAt" = $3, audience = $4::text::"RMHarkAudience"
       where id = $1`,
      [
        id(name),
        name === "gone" ? ago(1) : null,
        name === "over" ? ago(1) : null,
        name === "followers" ? "FOLLOWERS" : "PUBLIC",
      ],
    );
  }
  await db.query(
    `insert into rmheet (id, "userId", content, "updatedAt") values ($1, $2, 'Theirs', now()) on conflict (id) do nothing`,
    [id("theirs"), ids.other],
  );
  await db.query(`update rmheet set "seriesId" = null where id = $1`, [
    id("theirs"),
  ]);
  const items: [string, string][] = [
    ["p1", "s"],
    ["p2", "s"],
    ["gone", "s"],
    ["over", "s"],
    ["p3", "s"],
    ["theirs", "t"],
  ];
  for (const [n, [post, series_]] of items.entries()) {
    await put(world, "post_series_item", [
      { postId: id(post), seriesId: id(series_), position: n + 1 },
    ]);
    await db.query(`update rmheet set "seriesId" = $2 where id = $1`, [
      id(post),
      id(series_),
    ]);
  }
  await put(world, "post_series_follow", [
    { seriesId: id("t"), userId: ids.member, createdAt: ago(1) },
    { seriesId: id("s"), userId: ids.other, createdAt: ago(1) },
  ]);
}

const rows = (world: World) => {
  const mine = `${world.ids.member}-se-%`;
  return [
    {
      text: `select id, "userId", title, description, "postCount", "followCount", "updatedAt" from post_series
             where id like $1 or title like 'Made %' order by title, "userId"`,
      values: [mine],
    },
    {
      text: `select * from post_series_item where "seriesId" like $1 order by "postId"`,
      values: [mine],
    },
    {
      text: `select "seriesId", "userId" from post_series_follow where "seriesId" like $1 order by 1, 2`,
      values: [mine],
    },
    {
      text: `select id, "seriesId", "updatedAt" from rmheet where id like $1 order by id`,
      values: [mine],
    },
  ];
};

const write = { before: restore, rows, fresh: true };

const each = (world: World, path: (id: string) => string) =>
  ["s", "t", "empty", "none"].map((name) => path(at(world, name)));

export const series: Domain = {
  name: "series",
  async seed(world) {
    await restore(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/series", paths: ["/api/series"] },
    {
      endpoint: "POST /api/series",
      ...write,
      paths: ["/api/series"],
      bodies: [
        { title: "Made one" },
        { title: "  Made é  ", description: "  " },
        { title: "Made two", description: "x".repeat(280), more: 1 },
        { title: "M" },
        { title: "x".repeat(81) },
        { title: "Made", description: null },
        { title: "Made", description: "x".repeat(281) },
        {},
        "[]",
        "no",
      ],
    },
    {
      endpoint: "GET /api/series/$id",
      paths: (world) => each(world, (id) => `/api/series/${id}`),
    },
    {
      endpoint: "PATCH /api/series/$id",
      ...write,
      paths: (world) => each(world, (id) => `/api/series/${id}`),
      bodies: [
        { title: "Made new" },
        { description: "" },
        { title: "Made new", description: " Why " },
        {},
        { title: "" },
        { description: 1 },
        "no",
      ],
    },
    {
      endpoint: "DELETE /api/series/$id",
      ...write,
      paths: (world) => each(world, (id) => `/api/series/${id}`),
    },
    {
      endpoint: "PUT /api/series/$id/follow",
      ...write,
      paths: (world) => each(world, (id) => `/api/series/${id}/follow`),
    },
    {
      endpoint: "DELETE /api/series/$id/follow",
      ...write,
      paths: (world) => each(world, (id) => `/api/series/${id}/follow`),
    },
    {
      endpoint: "PATCH /api/series/$id/posts/$postId",
      ...write,
      paths: (world) =>
        [
          ["s", "p1"],
          ["s", "p2"],
          ["s", "p3"],
          ["s", "theirs"],
          ["s", "none"],
          ["t", "theirs"],
          ["none", "p1"],
        ].map(
          ([s, p]) => `/api/series/${at(world, s!)}/posts/${at(world, p!)}`,
        ),
      bodies: [{ direction: "up" }, { direction: "down" }, {}, "no"],
    },
    {
      endpoint: "DELETE /api/series/$id/posts/$postId",
      ...write,
      paths: (world) =>
        [
          ["s", "p2"],
          ["s", "gone"],
          ["s", "theirs"],
          ["t", "theirs"],
          ["none", "p1"],
        ].map(
          ([s, p]) => `/api/series/${at(world, s!)}/posts/${at(world, p!)}`,
        ),
    },
    {
      endpoint: "GET /api/series/post/$postId",
      fresh: true,
      before: restore,
      paths: (world) =>
        ["p1", "p2", "p3", "gone", "theirs", "free", "none"].map(
          (name) => `/api/series/post/${at(world, name)}`,
        ),
    },
  ],
};
