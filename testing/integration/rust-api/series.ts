/** Series of posts: listed, read, made, changed, followed and taken apart. */
import type { Case, Domain, Ids, World } from "./cases";
import { ago, put } from "./put";

const at = (ids: Ids, name: string) => `${ids.member}-se-${name}`;
const SERIES = ["mine", "empty", "theirs"];
const POSTS = ["a", "b", "c", "gone", "over", "t1", "t2"];

async function reset({ db, ids }: World) {
  const series = SERIES.map((name) => at(ids, name));
  await db.query(
    `delete from post_series where id = any($1) or "userId" = $2`,
    [series, ids.banned],
  );
  await db.query(
    `delete from post_series where "userId" = any($1) and title like 'New %'`,
    [Object.values(ids)],
  );
  await db.query(
    `insert into post_series (id, "userId", title, description, "postCount", "followCount", "createdAt", "updatedAt") values
     ($1, $4, 'Mine', 'About "é"', 5, 1, '2026-01-01', '2026-01-03'), ($2, $4, 'Empty', null, 0, 0, '2026-01-01', '2026-01-02'),
     ($3, $5, 'Theirs', null, 2, 0, '2026-01-01', '2026-01-02')`,
    [...series, ids.member, ids.other],
  );
  await db.query(
    `update rmheet set "seriesId" = case when id = any($2) then $3 else $4 end, "updatedAt" = '2020-01-01' where id = any($1)`,
    [
      POSTS.map((name) => at(ids, name)),
      POSTS.slice(0, 5).map((name) => at(ids, name)),
      series[0],
      series[2],
    ],
  );
  for (const [n, name] of POSTS.entries()) {
    await db.query(
      `insert into post_series_item ("postId", "seriesId", position) values ($1, $2, $3)`,
      [at(ids, name), series[n < 5 ? 0 : 2], n + 1],
    );
  }
  await db.query(
    `insert into post_series_follow ("seriesId", "userId", "createdAt") values ($1, $2, '2026-01-01'), ($3, $4, '2026-01-02')`,
    [series[0], ids.other, series[2], ids.member],
  );
  await db.query(`update post_series set "followCount" = 1 where id = $1`, [
    series[2],
  ]);
  // One member has as many as there may be.
  await db.query(
    `insert into post_series (id, "userId", title, "updatedAt") select $1 || n, $2, 'x', '2020-01-01' from generate_series(1, 50) as n`,
    [at(ids, "full-"), ids.banned],
  );
}

const rows: Case["rows"] = ({ ids }) => [
  {
    text: `select "userId", title, description, "postCount", "followCount", "updatedAt" from post_series
      where "userId" = any($1) and (id = any($2) or title like 'New %') order by "userId", title`,
    values: [[ids.member, ids.other], SERIES.map((name) => at(ids, name))],
  },
  {
    text: `select "postId", "seriesId", position from post_series_item where "postId" = any($1) order by "postId"`,
    values: [POSTS.map((name) => at(ids, name))],
  },
  {
    text: `select id, "seriesId", "updatedAt" from rmheet where id = any($1) order by id`,
    values: [POSTS.map((name) => at(ids, name))],
  },
  {
    text: `select "seriesId", "userId" from post_series_follow where "seriesId" = any($1) order by 1, 2`,
    values: [SERIES.map((name) => at(ids, name))],
  },
];

const junk = ["", "nonsense", "null", "[]", {}];
const each =
  (tail = "", names = SERIES) =>
  ({ ids }: World) =>
    [...names.map((name) => at(ids, name)), "none"].map(
      (id) => `/api/series/${id}${tail}`,
    );

function write(
  endpoint: string,
  paths: Case["paths"],
  bodies?: Case["bodies"],
): Case {
  return { endpoint, paths, bodies, rows, before: reset, fresh: true };
}

export const series: Domain = {
  name: "series",
  async seed(world) {
    const { ids } = world;
    const updatedAt = new Date();
    await put(
      world,
      "rmheet",
      POSTS.map((name, n) => ({
        id: at(ids, name),
        userId: n < 5 ? ids.member : ids.other,
        content: `Part ${name}`,
        createdAt: ago(1, n),
        updatedAt,
        ...(name === "gone" ? { deletedAt: updatedAt } : {}),
        ...(name === "over" ? { expiresAt: ago(1) } : {}),
      })),
    );
    await reset(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/series", paths: ["/api/series"], before: reset },
    { endpoint: "GET /api/series/$id", paths: each(), before: reset },
    {
      endpoint: "GET /api/series/post/$postId",
      paths: ({ ids }) =>
        [...POSTS.map((name) => at(ids, name)), "none"].map(
          (id) => `/api/series/post/${id}`,
        ),
      before: reset,
      fresh: true,
    },
    {
      ...write(
        "POST /api/series",
        ["/api/series"],
        [
          { title: " New one " },
          { title: "New two", description: "  " },
          { title: "New three", description: "d".repeat(280) },
          { title: "x" },
          { title: "x".repeat(81) },
          { title: "New", description: "d".repeat(281) },
          { description: "d" },
          ...junk,
        ],
      ),
      // A new row has an id of its own.
      unstable: ["id"],
    },
    write("PATCH /api/series/$id", each(), [
      { title: "New name" },
      { description: "" },
      { description: " New words " },
      { title: "x" },
      {},
      "nonsense",
      "[]",
    ]),
    write("DELETE /api/series/$id", each()),
    write("PUT /api/series/$id/follow", each("/follow")),
    write("DELETE /api/series/$id/follow", each("/follow")),
    write(
      "PATCH /api/series/$id/posts/$postId",
      ({ ids }) =>
        ["a", "b", "over", "t1", "none"].flatMap((post) =>
          ["mine", "theirs"].map(
            (name) => `/api/series/${at(ids, name)}/posts/${at(ids, post)}`,
          ),
        ),
      [{ direction: "up" }, { direction: "down" }, { direction: "x" }, {}],
    ),
    write("DELETE /api/series/$id/posts/$postId", ({ ids }) =>
      ["a", "t1", "none"].flatMap((post) =>
        ["mine", "theirs", "empty"].map(
          (name) => `/api/series/${at(ids, name)}/posts/${at(ids, post)}`,
        ),
      ),
    ),
  ],
};
