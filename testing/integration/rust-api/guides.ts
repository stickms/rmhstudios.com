import type { Domain, World } from "./cases";
import { ago, put } from "./rows";

const id = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-gd-${name}`;
const names = ["draft", "public", "removed", "theirs", "nothing"];

const guide = (
  world: World,
  name: string,
  authorId: string,
  more: Record<string, unknown> = {},
) => ({
  id: id(world, name),
  authorId,
  gameId: "vega",
  title: `Guide "${name}" é`,
  body: "Now 🎉 it says this",
  createdAt: new Date("2026-04-01"),
  updatedAt: new Date("2026-04-01"),
  ...more,
});

async function reset(world: World) {
  const { db, ids } = world;
  const like = `${id(world, "")}%`;
  await db.query(
    'delete from game_guide where "authorId" = any($1) or id like $2',
    [Object.values(ids), like],
  );
  await put(db, "game_guide", [
    guide(world, "draft", ids.member),
    guide(world, "public", ids.member, { published: true }),
    guide(world, "removed", ids.member, {
      published: true,
      moderatedAt: new Date("2026-04-02"),
    }),
    guide(world, "theirs", ids.other),
  ]);
  await put(
    db,
    "game_guide_revision",
    ["draft", "public", "removed", "theirs"].flatMap((name) =>
      [1, 2].map((n) => ({
        id: id(world, `${name}-r${n}`),
        guideId: id(world, name),
        body: `Version ${n} é`,
        note: n === 1 ? null : "second",
        createdAt: ago(10 - n, "day"),
      })),
    ),
  );
}

const rows = (world: World) => [
  {
    text: 'select title, body, "gameId", published, "authorId" from game_guide where "authorId" = any($1) order by title, "authorId"',
    values: [Object.values(world.ids)],
  },
  {
    text: `select g.title, r.body, r.note from game_guide_revision r join game_guide g on g.id = r."guideId"
      where g.id like $1 order by 1, 2, 3`,
    values: [`${id(world, "")}%`],
  },
];

const paths =
  (end = "") =>
  (world: World) =>
    names.map((name) => `/api/guides/${id(world, name)}${end}`);

export const guides: Domain = {
  name: "guides",
  async seed(world) {
    await reset(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/guides/$id", paths: paths(), before: reset },
    {
      endpoint: "GET /api/guides/$id/revisions",
      paths: paths("/revisions"),
      before: reset,
    },
    {
      endpoint: "GET /api/guides/$id/revisions/$revisionId",
      paths: (world) => [
        ...names.map(
          (name) =>
            `/api/guides/${id(world, name)}/revisions/${id(world, `${name}-r1`)}`,
        ),
        `/api/guides/${id(world, "draft")}/revisions/${id(world, "public-r1")}`,
      ],
      before: reset,
    },
    {
      endpoint: "POST /api/guides",
      paths: ["/api/guides"],
      bodies: [
        { gameId: "vega", title: "  A title  ", body: "  Text 👍  " },
        { gameId: "no-such-game", title: "A title", body: "Text" },
        { gameId: "vega", title: "ab", body: "Text" },
        { gameId: "vega", title: "A title", body: "   " },
        {},
      ],
      before: reset,
      rows,
    },
    {
      endpoint: "PUT /api/guides/$id",
      paths: paths(),
      bodies: [
        { body: "Changed", note: " why " },
        { body: "Now 🎉 it says this", title: "New title" },
        { note: "nothing else" },
        {},
        { title: "ab" },
        { body: null },
      ],
      before: reset,
      rows,
    },
    {
      endpoint: "DELETE /api/guides/$id",
      paths: paths(),
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/guides/$id/revisions/$revisionId/restore",
      paths: (world) => [
        ...names.map(
          (name) =>
            `/api/guides/${id(world, name)}/revisions/${id(world, `${name}-r2`)}/restore`,
        ),
        `/api/guides/${id(world, "draft")}/revisions/${id(world, "draft-r1")}/restore`,
        `/api/guides/${id(world, "draft")}/revisions/nothing/restore`,
      ],
      before: reset,
      rows,
    },
  ],
};
