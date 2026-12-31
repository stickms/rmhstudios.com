import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-rq-${name}`;

const request = (
  world: World,
  name: string,
  more: Record<string, unknown> = {},
) => ({
  id: id(world, name),
  authorId: id(world, "author"),
  title: `Request "${name}" é`,
  body: `Body of ${name} 🎉`,
  voteCount: 0,
  createdAt: new Date("2026-03-01"),
  updatedAt: new Date("2026-03-01"),
  ...more,
});

const votable = ["open", "voted", "merged", "shipped", "planned"];

async function reset(world: World) {
  const { db, ids } = world;
  const like = `${id(world, "")}%`;
  await db.query(
    'delete from feature_request where "authorId" = any($1) and id not like $2',
    [Object.values(ids), like],
  );
  await db.query('delete from feature_request_vote where "requestId" like $1', [
    like,
  ]);
  await put(db, "feature_request_vote", [
    { requestId: id(world, "voted"), userId: ids.other },
    { requestId: id(world, "voted"), userId: ids.member },
  ]);
  await db.query(
    `update feature_request f set "voteCount" = (select count(*) from feature_request_vote v where v."requestId" = f.id) where f.id like $1`,
    [like],
  );
}

const rows = (world: World) => [
  {
    text: 'select title, body, status::text, "voteCount", "authorId" from feature_request where "authorId" = any($1) order by title, "authorId"',
    values: [Object.values(world.ids)],
  },
  {
    text: 'select "voteCount", id from feature_request where id like $1 order by id',
    values: [`${id(world, "")}%`],
  },
  {
    text: 'select f.title, v."userId" from feature_request_vote v join feature_request f on f.id = v."requestId" where v."userId" = any($1) order by 1, 2',
    values: [Object.values(world.ids)],
  },
];

export const requests: Domain = {
  name: "requests",
  async seed(world) {
    const { db } = world;
    await people(db, [{ id: id(world, "author"), name: "Asker é" }]);
    await put(db, "feature_request", [
      request(world, "open"),
      request(world, "voted", { createdAt: ago(1, "day") }),
      request(world, "planned", { status: "PLANNED" }),
      request(world, "shipped", {
        status: "SHIPPED",
        officialNote: "Done now.",
      }),
      // Enough for a second page, some of one moment.
      ...Array.from({ length: 22 }, (_, i) =>
        request(world, `n${i}`, { voteCount: i % 3 }),
      ),
    ]);
    await put(db, "feature_request", [
      request(world, "merged", { mergedIntoId: id(world, "open") }),
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/requests",
      paths: [
        "/api/requests",
        ...["new", "status", "top"].map((sort) => `/api/requests?sort=${sort}`),
        "/api/requests?status=SHIPPED",
        "/api/requests?q=%20request%20",
        "/api/requests?q=%25",
        "/api/requests?q=nothingsaysthis",
        "/api/requests?limit=2&cursor=2",
        "/api/requests?cursor=x",
        "/api/requests?cursor=-5",
        "/api/requests?cursor=999999999999999999999",
        "/api/requests?limit=0",
        "/api/requests?limit=51",
        "/api/requests?status=open",
        "/api/requests?sort=",
        `/api/requests?q=${"x".repeat(81)}`,
      ],
    },
    {
      endpoint: "GET /api/requests/$id",
      paths: (world) =>
        ["open", "voted", "merged", "shipped", "nothing"].map(
          (name) => `/api/requests/${id(world, name)}`,
        ),
    },
    {
      endpoint: "POST /api/requests",
      paths: ["/api/requests"],
      bodies: [
        { title: "  A new request  ", body: "  What it should do 👍  " },
        { title: "short", body: "What it should do" },
        { title: "x".repeat(121), body: "What it should do" },
        { title: "Long enough", body: "too short" },
        { title: "Long enough" },
        {},
      ],
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/requests/$id/vote",
      paths: (world) =>
        [...votable, "nothing"].map(
          (name) => `/api/requests/${id(world, name)}/vote`,
        ),
      before: reset,
      rows,
    },
    {
      endpoint: "PATCH /api/requests/$id",
      paths: (world) =>
        ["open", "voted", "merged", "shipped", "nothing"].map(
          (name) => `/api/requests/${id(world, name)}`,
        ),
      bodies: [
        { status: "PLANNED" },
        { status: "SHIPPED" },
        { status: "DECLINED", officialNote: "  no  " },
        { status: "IN_PROGRESS", officialNote: "  Being built now 👍  " },
        { officialNote: null },
        { mergedIntoId: null },
        { mergedIntoId: "nothing" },
        { status: "OPEN", mergedIntoId: "cnothingatall" },
        {},
      ],
      before: async (world) => {
        await reset(world);
        const like = `${id(world, "")}%`;
        await world.db.query(
          `delete from notification where "entityType" = 'request' and "entityId" like $1`,
          [like],
        );
        await world.db.query(
          `update feature_request set status = 'OPEN', "officialNote" = null, "mergedIntoId" = null where id = $1`,
          [id(world, "open")],
        );
      },
      rows: (world) => [
        {
          text: 'select id, status::text, "officialNote", "mergedIntoId", "voteCount" from feature_request where id like $1 order by id',
          values: [`${id(world, "")}%`],
        },
        {
          text: `select "userId", preview, link from notification where "entityType" = 'request' and "entityId" like $1 order by 1, 2`,
          values: [`${id(world, "")}%`],
        },
      ],
    },
  ],
};
