/** Headline counts, a Log's versions, email recipients and campaigns, and new forecasting seasons. */
import type { Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-dsk-${name}`.slice(-38);
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
const slug = (world: World) =>
  `desk-${world.ids.member.slice(-10).toLowerCase()}`;

async function campaigns(world: World) {
  const { db, ids } = world;
  await db.query("delete from email_campaign");
  const campaign = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    authorId: ids.admin,
    subject: `Subject ${name} é`,
    body: "b",
    category: "product",
    audience: { mode: "manual", userIds: [] },
    contentHash: name,
    createdAt: day(2),
    ...more,
  });
  await insert(db, "email_campaign", [
    campaign("sent", { status: "sent", finishedAt: day(3), total: 3, sent: 3 }),
    campaign("stuck", { audience: {}, authorId: ids.other }),
    campaign("fresh", {
      createdAt: day(3),
      lastBatchAt: "2099-01-01T00:00:00Z",
    }),
  ]);
}

async function seasons(world: World) {
  const { db } = world;
  await db.query("delete from prediction_season where title like 'Case %'");
}

const seasonRows = () => [
  {
    text: `select s.title, s."startsAt", s."endsAt", m."predictionId" from prediction_season s
      join prediction_season_market m on m."seasonId" = s.id where s.title like 'Case %' order by 1, 4`,
  },
];

export const adminDesk: Domain = {
  name: "admin-desk",
  async seed(world) {
    const { db, ids } = world;
    await insert(db, "blog_post", [
      {
        id: id(world, "post"),
        slug: slug(world),
        title: "Post",
        date: "2026-01-01",
        description: "d",
        content: "c",
        updatedAt: day(1),
      },
    ]);
    const first = Number(Date.now() % 1_000_000_000) * 100;
    await insert(
      db,
      "blog_post_revision",
      [
        { authorId: ids.admin, content: "one two three", tags: ["a", "é"] },
        { authorId: null, content: "  one\u00a0two\n\n", tags: null },
        { authorId: "nobody-there", content: "", tags: [] },
        { authorId: ids.other, content: "a b c d e", tags: [] },
      ].map((revision, n) => ({
        id: first + n,
        postId: id(world, "post"),
        title: `Version ${n}`,
        description: "d é",
        createdAt: day(2 + n),
        ...revision,
      })),
    );
    await insert(
      db,
      "prediction",
      ["OPEN", "RESOLVED_YES", "DENIED"].map((status, n) => ({
        id: id(world, `market-${n}`),
        title: `Market ${n}`,
        status,
        updatedAt: day(1),
      })),
    );
    return { revision: String(first) };
  },
  cases: [
    { endpoint: "GET /api/admin/analytics", paths: ["/api/admin/analytics"] },
    {
      endpoint: "GET /api/admin/blog/$slug/revisions",
      paths: (world: World) => [
        `/api/admin/blog/${slug(world)}/revisions`,
        "/api/admin/blog/nothing/revisions",
      ],
    },
    {
      endpoint: "GET /api/admin/blog/$slug/revisions/$id",
      paths: (world: World) =>
        [0, 1, 2, 3, 99]
          .map(
            (n) =>
              `/api/admin/blog/${slug(world)}/revisions/${Number(world.seeded["admin-desk"] ?? 0) + n}`,
          )
          .concat(
            `/api/admin/blog/${slug(world)}/revisions/x`,
            `/api/admin/blog/${slug(world)}/revisions/1234567890123456789`,
            "/api/admin/blog/nothing/revisions/1",
          ),
    },
    {
      endpoint: "GET /api/admin/email/users",
      paths: [
        "?q=integ",
        "?q=%20%C3%96ther%20",
        "?q=example.test",
        "?q=nothing-at-all",
        "?q=%20",
        "",
        `?q=${"x".repeat(101)}`,
      ].map((query) => `/api/admin/email/users${query}`),
    },
    {
      endpoint: "GET /api/admin/email/campaigns",
      paths: ["/api/admin/email/campaigns"],
      before: campaigns,
    },
    {
      endpoint: "POST /api/admin/forecasting/seasons",
      paths: ["/api/admin/forecasting/seasons"],
      bodies: (world: World) => {
        const open = id(world, "market-0");
        const won = id(world, "market-1");
        const dates = {
          startsAt: "2027-01-01T00:00:00Z",
          endsAt: "2027-02-01T00:00:00Z",
        };
        return [
          { title: " Case season é ", marketIds: [open, won, open] },
          { title: "Case dated", marketIds: [open], ...dates },
          { title: "Case half", marketIds: [open], startsAt: dates.startsAt },
          {
            title: "Case back",
            marketIds: [open],
            startsAt: dates.endsAt,
            endsAt: dates.startsAt,
          },
          { title: "Case gone", marketIds: [id(world, "market-2")] },
          { title: "Case none", marketIds: [] },
          { title: "Ca", marketIds: [open] },
          { title: "Case many", marketIds: Array(31).fill(open) },
        ];
      },
      before: seasons,
      rows: seasonRows,
    },
  ],
};
