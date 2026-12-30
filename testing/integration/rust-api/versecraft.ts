import type { Domain, World } from "./cases";
import { insert } from "./insert";

const day = (n: number) => new Date(Date.UTC(2026, 0, 1 + n)).toISOString();
const at = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 16)}-vc-${name}`;
const listings = [
  "one",
  "two",
  "theirs",
  "removed",
  "banned",
  "blocked",
  "none",
];

const putBack = async (world: World) => {
  const { db, ids } = world;
  const people = [ids.member, ids.other, ids.admin, ids.banned];
  for (const table of [
    "versecraft_save",
    "versecraft_progress",
    "versecraft_seed_rating",
  ])
    await db.query(`delete from ${table} where "userId" = any($1)`, [people]);
  await db.query(
    `delete from versecraft_seed_listing where "authorId" = any($1)`,
    [people],
  );
  await insert(db, "versecraft_save", [
    {
      id: at(world, "save"),
      userId: ids.member,
      saveData: { chapter: 2, flags: ["é", '"'], n: 1e-7 },
      updatedAt: day(1),
    },
  ]);
  await insert(db, "versecraft_progress", [
    {
      id: at(world, "progress"),
      userId: ids.member,
      completedChapters: ["a", "b"],
      unlockedEndings: [],
      completedRoutes: ["r"],
      totalPoemsWritten: 3,
      totalPlaytime: 400,
      updatedAt: day(1),
    },
  ]);
  const listing = (name: string, authorId: string, more = {}) => ({
    id: at(world, name),
    seed: at(world, name),
    title: `Story "${name}" é`,
    authorId,
    createdAt: day(1),
    ...more,
  });
  await insert(db, "versecraft_seed_listing", [
    listing("one", ids.member, { ratingSum: 900_000, ratingCount: 7 }),
    listing("two", ids.member, { ratingSum: 900_000, createdAt: day(2) }),
    listing("theirs", ids.other, {
      ratingSum: 900_004,
      ratingCount: 1,
      createdAt: day(3),
    }),
    listing("removed", ids.member, { moderatedAt: day(4), createdAt: day(4) }),
    listing("banned", ids.banned, { createdAt: day(5) }),
    listing("blocked", ids.admin, { createdAt: day(6) }),
  ]);
  await insert(db, "versecraft_seed_rating", [
    { listingId: at(world, "theirs"), userId: ids.member, stars: 4 },
    { listingId: at(world, "one"), userId: ids.other, stars: 2 },
  ]);
};

const rows = ({ ids }: World) => {
  const values = [[ids.member, ids.other, ids.admin, ids.banned]];
  return [
    {
      text: `select "userId", "saveData", "updatedAt" from versecraft_save where "userId" = any($1) order by "userId"`,
      values,
    },
    {
      text: `select "userId", "completedChapters", "unlockedEndings", "completedRoutes", "totalPoemsWritten",
        "totalPlaytime", "updatedAt" from versecraft_progress where "userId" = any($1) order by "userId"`,
      values,
    },
    {
      text: `select id, title, "ratingSum", "ratingCount", forks, "moderatedAt" from versecraft_seed_listing
        where "authorId" = any($1) order by id`,
      values,
    },
    {
      text: `select "listingId", "userId", stars from versecraft_seed_rating where "userId" = any($1)
        order by "listingId", "userId"`,
      values,
    },
  ];
};

export const versecraft: Domain = {
  name: "versecraft",
  async seed(world) {
    const { db, ids } = world;
    await insert(
      db,
      "versecraft_world",
      listings.map((name) => ({
        id: at(world, name),
        seed: at(world, name),
        mcPrompt: "",
        source: "fallback",
        world: {},
        plays: 0,
      })),
    );
    await putBack(world);
    await insert(db, "user_block", [
      { id: at(world, "block"), blockerId: ids.other, blockedId: ids.admin },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/versecraft/progress",
      before: putBack,
      paths: ["/api/versecraft/progress"],
    },
    {
      endpoint: "GET /api/versecraft/save",
      before: putBack,
      paths: ["/api/versecraft/save"],
    },
    {
      endpoint: "POST /api/versecraft/save",
      paths: ["/api/versecraft/save"],
      before: putBack,
      rows,
      bodies: [
        { saveData: { b: 1, a: [null, "👍"] } },
        { saveData: [1], progress: {} },
        { saveData: {}, progress: { completedChapters: ["c"], more: 1 } },
        {
          saveData: {},
          progress: { totalPoemsWritten: 9, totalPlaytime: -1 },
        },
        { saveData: {}, progress: { totalPlaytime: 1.5 } },
        { saveData: {}, progress: { totalPlaytime: 3e9 } },
        { saveData: "x".repeat(10) },
        { saveData: { big: "x".repeat(500_001) } },
        { saveData: {}, progress: null },
        { saveData: {}, progress: { completedRoutes: [1] } },
        { progress: {} },
        {},
        [],
        "",
      ],
    },
    {
      endpoint: "GET /api/versecraft/seeds",
      before: putBack,
      paths: ["", "sort=new", "sort=top", "sort=x", "sort=new&sort=top"].map(
        (query) => `/api/versecraft/seeds?${query}`,
      ),
    },
    {
      endpoint: "DELETE /api/versecraft/seeds/$id",
      paths: (world) =>
        listings.map((name) => `/api/versecraft/seeds/${at(world, name)}`),
      before: putBack,
      rows,
      bodies: [""],
    },
    {
      endpoint: "POST /api/versecraft/seeds/fork",
      paths: ["/api/versecraft/seeds/fork"],
      before: putBack,
      rows,
      bodies: (world) => [
        ...listings.map((name) => ({ listingId: at(world, name) })),
        { listingId: "" },
        {},
      ],
    },
    {
      endpoint: "POST /api/versecraft/seeds/rate",
      paths: ["/api/versecraft/seeds/rate"],
      before: putBack,
      rows,
      bodies: (world) => [
        ...listings.map((name) => ({ listingId: at(world, name), stars: 5 })),
        { listingId: at(world, "one"), stars: 0 },
        { listingId: at(world, "one"), stars: 6 },
        { listingId: at(world, "one"), stars: 2.5 },
        {},
      ],
    },
  ],
};
