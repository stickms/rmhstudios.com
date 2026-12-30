import type { Case, Domain } from "./cases";

const profile =
  (columns: string): Case["rows"] =>
  ({ ids }) => [
    {
      text: `select "userId", ${columns}, "updatedAt" from user_profile where "userId" = any($1) order by "userId"`,
      values: [Object.values(ids)],
    },
  ];
/** One member has no row yet: the first switch makes it. */
const start: Case["before"] = async ({ db, ids }) => {
  await db.query('delete from user_profile where "userId" = any($1)', [
    [ids.member, ids.admin],
  ]);
  await db.query(
    `insert into user_profile (id, "userId", "hideCountsOnMine", "showContentWarnings", "updatedAt") values ($1, $1, true, true, '2020-01-01')
     on conflict ("userId") do update set "hideCountsOnMine" = true, "hideCountsInFeed" = false, "showContentWarnings" = true, "updatedAt" = '2020-01-01'`,
    [ids.other],
  );
};

export const settings: Domain = {
  name: "settings",
  cases: [
    {
      endpoint: "GET /api/settings/content-warnings",
      paths: ["/api/settings/content-warnings"],
      before: start,
    },
    {
      endpoint: "POST /api/settings/content-warnings",
      paths: ["/api/settings/content-warnings"],
      bodies: [
        { showContentWarnings: true },
        { showContentWarnings: false, more: 1 },
        { showContentWarnings: "true" },
        {},
      ],
      before: start,
      rows: profile('"showContentWarnings"'),
    },
    {
      endpoint: "GET /api/settings/quiet-counts",
      paths: ["/api/settings/quiet-counts"],
      before: start,
    },
    {
      endpoint: "PUT /api/settings/quiet-counts",
      paths: ["/api/settings/quiet-counts"],
      bodies: [
        { hideCountsInFeed: true },
        { hideCountsOnMine: false },
        { hideCountsOnMine: true, hideCountsInFeed: true },
        { hideCountsOnMine: null },
        { hideCountsOnMine: true, more: 1 },
        {},
      ],
      before: start,
      rows: profile('"hideCountsOnMine", "hideCountsInFeed"'),
    },
    {
      endpoint: "GET /api/settings/alt-text",
      paths: ["/api/settings/alt-text"],
    },
    {
      endpoint: "POST /api/settings/alt-text",
      paths: ["/api/settings/alt-text"],
      bodies: [
        { requireAltText: true },
        { requireAltText: false },
        { requireAltText: 1 },
      ],
      rows: ({ ids }) => [
        {
          text: 'select id, "requireAltText", "updatedAt" from "user" where id = any($1) order by id',
          values: [Object.values(ids)],
        },
      ],
    },
  ],
};
