import type { Case, Domain, World } from "./cases";
import { ago, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;

async function restore(world: World) {
  const { member, other } = world.ids;
  await world.db.query(`delete from feature_request where id like $1`, [
    `${member}-rv%`,
  ]);
  const request = (name: string, extra: Record<string, unknown>) => ({
    id: at(world, name),
    authorId: other,
    title: `Vote ${name}`,
    body: "Vote body here",
    updatedAt: ago(1, "day"),
    createdAt: ago(1, "day"),
    ...extra,
  });
  await put(world.db, "feature_request", [
    request("rv-open", { voteCount: 1 }),
    request("rv-voted", { voteCount: 2 }),
    request("rv-merged", { mergedIntoId: at(world, "rv-open") }),
    request("rv-shipped", { status: "SHIPPED" }),
    request("rv-zero", { voteCount: 0 }),
  ]);
  await put(world.db, "feature_request_vote", [
    { requestId: at(world, "rv-voted"), userId: member },
    { requestId: at(world, "rv-zero"), userId: member },
  ]);
}

const rows: Case["rows"] = (world) => [
  {
    text: `select id, "voteCount" from feature_request where id like $1 order by 1`,
    values: [`${world.ids.member}-rv%`],
  },
  {
    text: `select "requestId", "userId" from feature_request_vote where "requestId" like $1 order by 1, 2`,
    values: [`${world.ids.member}-rv%`],
  },
];

export const requests: Domain = {
  name: "requests",
  async seed(world) {
    const { member, other } = world.ids;
    const id = (name: string) => `${member}-${name}`;
    const statuses = ["OPEN", "PLANNED", "IN_PROGRESS", "SHIPPED", "DECLINED"];
    await put(
      world.db,
      "feature_request",
      Array.from({ length: 26 }, (_, n) => ({
        id: id(`rq${String(n).padStart(2, "0")}`),
        authorId: n % 2 ? other : member,
        title: `Request "${n}" 👍 ${n % 3 ? "kumquat" : "plum"}`,
        body: `Body of request ${n}`,
        status: statuses[n % 5],
        officialNote: n % 5 > 2 ? "An official reply" : null,
        mergedIntoId: n === 7 ? id("rq02") : null,
        voteCount: n % 4,
        createdAt: ago(3 + (n >> 1), "day"),
        updatedAt: new Date(),
      })),
    );
    await put(
      world.db,
      "feature_request_vote",
      [2, 3].map((n) => ({ requestId: id(`rq0${n}`), userId: member })),
    );
    return { requests: member };
  },
  cases: [
    {
      endpoint: "GET /api/requests",
      paths: [
        "/api/requests",
        "/api/requests?sort=new&limit=5",
        "/api/requests?sort=status&limit=5&cursor=5",
        "/api/requests?status=OPEN",
        "/api/requests?q=%20KUMQUAT%20",
        "/api/requests?q=nothingatall",
        "/api/requests?cursor=abc",
        "/api/requests?cursor=1000",
        "/api/requests?limit=0",
        "/api/requests?limit=",
        "/api/requests?status=open",
        "/api/requests?sort=x",
        `/api/requests?q=${"x".repeat(81)}`,
      ],
      nodes: () => ["/api/requests?cursor=-3"],
    },
    {
      endpoint: "GET /api/requests/$id",
      paths: (world) =>
        ["rq00", "rq03", "rq07", "nothing"].map(
          (n) => `/api/requests/${at(world, n)}`,
        ),
    },
    {
      endpoint: "POST /api/requests/$id/vote",
      paths: (world) =>
        [
          "rv-open",
          "rv-voted",
          "rv-merged",
          "rv-shipped",
          "rv-zero",
          "nothing",
        ].map((n) => `/api/requests/${at(world, n)}/vote`),
      bodies: [{}],
      before: restore,
      rows,
    },
  ],
};
