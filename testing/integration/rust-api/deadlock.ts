import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const OLD = "2026-01-02T03:04:05.678Z";
/** Slugs are letters and digits, and the run's own. */
const slug = (world: World, name: string) =>
  `${name}${world.ids.member
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "")
    .slice(-10)}`.slice(0, 16);
const ACCOUNTS = [900_001, 900_002, 900_003];

async function reset(world: World) {
  const { db, ids } = world;
  const all = [ids.member, ids.other, ids.admin, ids.banned];
  await db.query('delete from deadlock_build where "ownerId" = any($1)', [all]);
  await db.query(
    'delete from deadlock_stack_member where "accountId" = any($1)',
    [ACCOUNTS],
  );
  await db.query("delete from deadlock_settings");
  const build = (
    name: string,
    ownerId: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: `${ids.member}-${name}`,
    slug: slug(world, name),
    ownerId,
    heroId: 1,
    name,
    phases: [],
    abilityOrder: [],
    visibility: "PUBLIC",
    saveCount: 1,
    forkCount: 0,
    createdAt: OLD,
    updatedAt: OLD,
    ...more,
  });
  await insert(db, "deadlock_build", [
    build("origin", ids.other, { forkCount: 2 }),
    build("mine", ids.member, { forkOfId: `${ids.member}-origin` }),
    build("shut", ids.other, { visibility: "PRIVATE" }),
    build("gone", ids.other, { moderatedAt: OLD }),
    build("held", ids.member, { moderatedAt: OLD }),
  ]);
  await insert(db, "deadlock_build_save", [
    { userId: ids.member, buildId: `${ids.member}-origin`, createdAt: OLD },
  ]);
  await insert(
    db,
    "deadlock_player",
    ACCOUNTS.map((accountId) => ({
      accountId,
      createdAt: OLD,
      updatedAt: OLD,
    })),
  );
  await insert(
    db,
    "deadlock_stack_member",
    ACCOUNTS.map((accountId, sortOrder) => ({
      accountId,
      sortOrder,
      nickname: "n",
      createdAt: OLD,
      updatedAt: OLD,
    })),
  );
}

const rows =
  (...queries: string[]) =>
  () =>
    queries.map((text) => ({ text }));

const BUILDS = rows(
  'select slug, "saveCount", "forkCount" from deadlock_build order by slug',
  'select "userId", "buildId" from deadlock_build_save order by "userId", "buildId"',
);
const STACK = rows(
  'select "accountId", "displayName", nickname, bio, "sortOrder" from deadlock_stack_member order by "accountId"',
);
const SETTINGS = rows(
  'select "rankedWeight", "unrankedWeight", "brawlWeight", "updatedById" from deadlock_settings',
);

const write = (
  endpoint: string,
  paths: Case["paths"],
  bodies: Case["bodies"],
  read: Case["rows"],
): Case => ({
  endpoint,
  paths,
  ...(bodies ? { bodies } : {}),
  before: reset,
  rows: read,
});

const builds = (tail: string) => (world: World) => [
  ...["origin", "mine", "shut", "gone", "held"].map(
    (name) => `/api/deadlock/member-builds/${slug(world, name)}${tail}`,
  ),
  `/api/deadlock/member-builds/nothing00${tail}`,
  `/api/deadlock/member-builds/NO${tail}`,
];
const members = [...ACCOUNTS, 5, 0, 99_999_999_999, "x"].map(
  (id) => `/api/deadlock/members/${id}`,
);

/** Two at one moment, one saved, one of the stack's members with a Steam sign-in. */
async function read(world: World) {
  await reset(world);
  const { db, ids } = world;
  await db.query(`delete from account where id = $1`, [`${ids.member}-steam`]);
  await db.query(
    `insert into account (id, "userId", "providerId", "accountId", "createdAt", "updatedAt")
      values ($1, $2, 'steam', '76561197960266728', now(), now())`,
    [`${ids.member}-steam`, ids.member],
  );
  await db.query(
    `update deadlock_build set phases = $2, "abilityOrder" = '{1,2,9007199254740}', "itemIds" = '{1,2,3,4,5,6,7,8,9,10}',
      "heroId" = 7, "saveCount" = 3 where id = $1`,
    [
      `${ids.member}-origin`,
      JSON.stringify([{ name: "Early \"q\" 🎲", items: [{ id: 1 }] }]),
    ],
  );
}

const reading = (endpoint: string, paths: Case["paths"]): Case => ({
  endpoint,
  paths,
  before: read,
});

export const deadlock: Domain = {
  name: "deadlock",
  cases: [
    reading("GET /api/deadlock/my-builds", ["/api/deadlock/my-builds"]),
    reading("GET /api/deadlock/member-builds/$slug", builds("")),
    reading("GET /api/deadlock/community-builds", (world) => [
      "/api/deadlock/community-builds",
      ...[
        "sort=new",
        "sort=top",
        "sort=old",
        "hero=7",
        "hero=0",
        "hero=%201%20",
        `author=${world.ids.other}`,
        "author=%20",
        "start=1",
        "start=2401",
        "q=",
        "q=%20%20",
      ].map((query) => `/api/deadlock/community-builds?${query}`),
    ]),
    write(
      "POST /api/deadlock/member-builds/$slug/save",
      builds("/save"),
      undefined,
      BUILDS,
    ),
    write(
      "DELETE /api/deadlock/member-builds/$slug",
      builds(""),
      undefined,
      BUILDS,
    ),
    write(
      "PUT /api/deadlock/stack/order",
      ["/api/deadlock/stack/order"],
      [
        { accountIds: [ACCOUNTS[2], ACCOUNTS[2], 7, ACCOUNTS[0]] },
        { accountIds: [] },
        { accountIds: [0] },
        {},
      ],
      STACK,
    ),
    write(
      "PATCH /api/deadlock/members/$accountId",
      members,
      [
        { displayName: " Name " },
        { nickname: "  " },
        { bio: null },
        { bio: "b".repeat(241) },
        {},
      ],
      STACK,
    ),
    write("DELETE /api/deadlock/members/$accountId", members, undefined, STACK),
    write(
      "PUT /api/deadlock/settings",
      ["/api/deadlock/settings"],
      [
        { weights: { ranked: 1.005, unranked: 0, brawl: 2 } },
        { weights: { ranked: 3, unranked: 0, brawl: 0 } },
        { weights: {} },
        {},
      ],
      SETTINGS,
    ),
  ],
};
