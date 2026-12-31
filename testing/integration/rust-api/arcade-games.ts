import { randomUUID } from "node:crypto";
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

/** Rows of the games' own boards: ties, an owner who hid, a banned owner, and rows nobody owns. */
async function boards(world: World) {
  const { member, other, admin, banned } = world.ids;
  const owners = [null, member, other, admin, banned, null, null];
  const at = "2026-01-02T03:04:05.006";
  for (const table of [
    "VoidBreakerPlayer",
    "NeonDriftwayPlayer",
    "VegaPlayer",
    "SignalForgePlayer",
    "LaundryPlayer",
    "GabrielsHornPlayer",
  ]) {
    await insert(
      world.db,
      table,
      Array.from({ length: 60 }, (_, n) => ({
        id: randomUUID(),
        username: `${member}-${table}-${n} "é" 👍`,
        userId: owners[n % owners.length],
        updatedAt: at,
        ...{
          VoidBreakerPlayer: { highScore: 9000 - Math.floor(n / 2) },
          NeonDriftwayPlayer: { highScore: 9000 - Math.floor(n / 2) },
          VegaPlayer: {
            highestLevel: 900 - (n % 5),
            highestLoop: 9 - (n % 3),
            gamesPlayed: 1,
          },
          SignalForgePlayer: {
            highScore: 9000 - (n % 7),
            floorReached: n % 4,
            gamesPlayed: n,
          },
          LaundryPlayer: {
            highScore: n % 11 === 0 ? 0 : 9000 - (n % 7),
            versusPlayed: n % 3,
            versusWins: 90 - (n % 4),
            versusBest: n % 5,
            gamesPlayed: n,
          },
          GabrielsHornPlayer: {
            wins: 90 - (n % 4),
            gamesPlayed: n % 6,
            bestHand: n % 2 ? n : null,
          },
        }[table],
      })),
    );
  }
  await world.db.query(
    `insert into user_profile (id, "userId", "hideFromLeaderboards", "updatedAt") values ($1, $1, true, now())
     on conflict ("userId") do update set "hideFromLeaderboards" = true`,
    [other],
  );
  return {};
}

const board = (name: string, queries: string[] = [""]): Case => ({
  endpoint: `GET /api/${name}/leaderboard`,
  // `v` keeps a run from being answered out of an earlier one's cache.
  paths: ({ ids }) =>
    queries.map((query) => `/api/${name}/leaderboard?${query}&v=${ids.member}`),
  readers: ["nobody", "member"],
});

const LIMITS = [
  "",
  "limit=1",
  "limit=50",
  "limit=51",
  "limit=0",
  "limit=",
  "limit=1.5",
  "limit=x",
  "limit=3&limit=x",
];

export const arcadeBoards: Domain = {
  name: "arcade-boards",
  seed: boards,
  cases: [
    board("void-breaker"),
    board("neon-driftway"),
    board("vega"),
    board("signal-forge"),
    board("laundry-sort", [
      ...LIMITS,
      "mode=solo",
      "mode=versus",
      "mode=versus&limit=50",
      "mode=",
      "mode=x",
      "mode=x&mode=solo",
    ]),
    board("gabriels-horn", LIMITS),
  ],
};

const list = (world: World, name: string) => `${world.ids.member}-${name}`;
const ITEMS = [{ title: '  A "é" ', minutes: 5, extra: 1 }];

/** Puts the lists back that a write changes, and takes away what it made. */
const lists: Case["before"] = async (world) => {
  const { db, ids } = world;
  await db.query('delete from marathon_list where "userId" = any($1)', [
    Object.values(ids),
  ]);
  await insert(
    db,
    "marathon_list",
    ["mine", "other", "same"].map((name) => ({
      id: list(world, name),
      userId: name === "other" ? ids.other : ids.member,
      title: `List ${name}`,
      deadline: "2026-05-06",
      items: [{ title: "x", minutes: 3 }],
      shareId: list(world, name).slice(-24),
      createdAt: "2026-01-01T00:00:00.000",
      updatedAt: "2026-01-02T00:00:00.000",
    })),
  );
};
const listRows: Case["rows"] = ({ ids }) => [
  {
    text: `select "userId", title, items, deadline, length("shareId") as share,
             "updatedAt" > '2026-01-02' as touched from marathon_list where "userId" = any($1) order by "userId", title, id`,
    values: [Object.values(ids)],
  },
];
const BODIES = [
  { title: " T ", deadline: "2026-13-99", items: ITEMS },
  {
    title: "t".repeat(120),
    deadline: "2026-01-01",
    items: Array(150).fill(ITEMS[0]),
  },
  { title: "t".repeat(121), deadline: "2026-01-01", items: ITEMS },
  { title: " ", deadline: "2026-01-01", items: ITEMS },
  { title: "t", deadline: "26-01-01", items: ITEMS },
  { title: "t", deadline: "2026-01-01\n", items: ITEMS },
  { title: "t", deadline: "2026-01-01", items: [] },
  { title: "t", deadline: "2026-01-01", items: Array(151).fill(ITEMS[0]) },
  { title: "t", deadline: "2026-01-01", items: [{ title: "a", minutes: 0 }] },
  {
    title: "t",
    deadline: "2026-01-01",
    items: [{ title: "a", minutes: 2001 }],
  },
  { title: "t", deadline: "2026-01-01", items: [{ title: "a", minutes: 1.5 }] },
  { title: "t", deadline: "2026-01-01", items: [{ title: "a", minutes: "1" }] },
  {},
  [],
  "x",
];

export const marathon: Domain = {
  name: "marathon-lists",
  cases: [
    {
      endpoint: "GET /api/marathon-lists",
      paths: ["/api/marathon-lists"],
      before: lists,
    },
    {
      endpoint: "GET /api/marathon-lists/shared/$shareId",
      paths: (world) => [
        `/api/marathon-lists/shared/${list(world, "mine").slice(-24)}`,
        "/api/marathon-lists/shared/nothing",
      ],
      before: lists,
    },
    {
      endpoint: "POST /api/marathon-lists",
      paths: ["/api/marathon-lists"],
      bodies: BODIES,
      before: lists,
      rows: listRows,
      unstable: ["id"],
    },
    {
      endpoint: "PUT /api/marathon-lists/$id",
      paths: (world) =>
        ["mine", "other", "nothing"].map(
          (name) => `/api/marathon-lists/${list(world, name)}`,
        ),
      bodies: BODIES.slice(0, 4),
      before: lists,
      rows: listRows,
    },
    {
      endpoint: "DELETE /api/marathon-lists/$id",
      paths: (world) =>
        ["mine", "other", "nothing"].map(
          (name) => `/api/marathon-lists/${list(world, name)}`,
        ),
      before: lists,
      rows: listRows,
    },
  ],
};

/** A save, a livery and what is tracked, as they were. */
const kept: Case["before"] = async ({ db, ids }) => {
  const all = Object.values(ids);
  for (const table of [
    "temple_of_joy_save",
    "ndw_livery",
    "achievement_track",
    "user_achievement",
  ]) {
    await db.query(`delete from ${table} where "userId" = any($1)`, [all]);
  }
  await insert(db, "temple_of_joy_save", [
    {
      id: `${ids.member}-toj`,
      userId: ids.member,
      saveData: {
        b: 1,
        a: [1.5, "é"],
        lifetimeJoy: 1e120,
        playtime: 7265.4321,
      },
      updatedAt: "2026-01-02T00:00:00.000",
    },
    {
      id: `${ids.other}-toj`,
      userId: ids.other,
      saveData: { lifetimeJoy: 3600, playtime: 3599 },
      updatedAt: "2026-01-02T00:00:00.000",
    },
  ]);
  await insert(db, "ndw_livery", [
    {
      userId: ids.member,
      code: "ND1-000000-ffffff-123abc-4",
      updatedAt: "2026-01-02T00:00:00.000",
    },
  ]);
  await insert(db, "achievement_track", [
    {
      userId: ids.other,
      achievementId: "gone-from-the-catalogue",
      createdAt: "2026-01-01T00:00:00.000",
    },
  ]);
};
const after =
  (table: string, columns: string): Case["rows"] =>
  ({ ids }) => [
    {
      text: `select "userId", ${columns} from ${table} where "userId" = any($1) order by "userId", 2`,
      values: [Object.values(ids)],
    },
  ];
export const gameSaves: Domain = {
  name: "game-saves",
  cases: [
    {
      endpoint: "GET /api/temple-of-joy/save",
      paths: ["/api/temple-of-joy/save"],
      before: kept,
    },
    {
      endpoint: "DELETE /api/temple-of-joy/save",
      paths: ["/api/temple-of-joy/save"],
      before: kept,
      rows: after("temple_of_joy_save", '"saveData"'),
    },
    {
      endpoint: "GET /api/temple-of-joy/efficiency",
      paths: ["/api/temple-of-joy/efficiency"],
      before: kept,
    },
    {
      endpoint: "GET /api/neon-driftway/livery",
      paths: ["/api/neon-driftway/livery"],
      before: kept,
    },
    {
      endpoint: "PUT /api/neon-driftway/livery",
      paths: ["/api/neon-driftway/livery"],
      bodies: [
        { code: "ND1-abcdef-012345-6789ab-0", more: 1 },
        { code: "ND1-ABCDEF-012345-6789ab-0" },
        { code: "ND1-abcdef-012345-6789ab-5" },
        { code: "nd1-abcdef-012345-6789ab-1" },
        { code: "ND1-abcdef-012345-6789ab-1\n" },
        { code: 1 },
        {},
      ],
      before: kept,
      rows: after("ndw_livery", "code"),
    },
  ],
};

/** Ids of the catalogue: a secret, five open ones, and one more. */
const open = async () => {
  const { ACHIEVEMENTS } = await import("../../../lib/achievements/catalog");
  return {
    secret: ACHIEVEMENTS.find((one) => one.secret)?.id ?? "no-secret",
    open: ACHIEVEMENTS.filter((one) => !one.secret).map((one) => one.id),
  };
};
const ids = await open();

/** Four are tracked, one is unlocked, and both sides of a comparison have some. */
const tracked: Case["before"] = async (world) => {
  await kept(world);
  const { db, ids: who } = world;
  await insert(
    db,
    "achievement_track",
    ids.open.slice(0, 4).map((achievementId, n) => ({
      userId: who.member,
      achievementId,
      createdAt: `2026-01-0${4 - n}T00:00:00.000`,
    })),
  );
  const have = (
    userId: string,
    achievementId: string,
    progress: number,
    unlocked: boolean,
  ) => ({
    id: `${userId}-${achievementId}`,
    userId,
    achievementId,
    progress,
    unlockedAt: unlocked ? "2026-01-05T06:07:08.009" : null,
    updatedAt: "2026-01-05T00:00:00.000",
  });
  await insert(db, "user_achievement", [
    have(who.member, ids.open[5]!, 3, true),
    have(who.member, ids.open[6]!, 999999, false),
    have(who.other, ids.open[5]!, 1, true),
    have(who.other, ids.open[7]!, 1, true),
    have(who.other, ids.secret, 1, true),
    have(who.admin, ids.secret, 1, true),
  ]);
};

export const achievementTracks: Domain = {
  name: "achievement-tracks",
  cases: [
    {
      endpoint: "GET /api/achievements/tracked",
      paths: ["/api/achievements/tracked"],
      before: tracked,
    },
    {
      endpoint: "PUT /api/achievements/tracked/$achievementId",
      paths: [
        ids.open[0]!,
        ids.open[5]!,
        ids.open[8]!,
        ids.secret,
        "nothing",
      ].map((id) => `/api/achievements/tracked/${id}`),
      before: tracked,
      rows: after("achievement_track", '"achievementId"'),
    },
    {
      endpoint: "DELETE /api/achievements/tracked/$achievementId",
      paths: [ids.open[0]!, ids.open[8]!, "nothing"].map(
        (id) => `/api/achievements/tracked/${id}`,
      ),
      before: tracked,
      rows: after("achievement_track", '"achievementId"'),
    },
    {
      endpoint: "GET /api/achievements/compare",
      paths: ({ ids: who }) =>
        [
          who.member,
          who.other,
          who.admin,
          who.banned,
          "nobody-at-all",
          `%20${who.other}%20`,
          "a%2Fb",
          "",
          "x".repeat(65),
        ]
          .map((name) => `/api/achievements/compare?with=${name}`)
          .concat("/api/achievements/compare"),
      before: tracked,
    },
  ],
};
