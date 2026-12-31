/**
 * The Deadlock endpoints that may ask the community API, Steam or a model (`endpoints/deadlock_live.rs`, and the build
 * writes of `deadlock.rs`). Nothing here may reach them: only what is refused first, or answered from the tables. What a
 * real service would say is in the Rust tests, with a fake in its place. The assets and the patch notes have no such
 * request and stay in `UNPROVEN`.
 */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const STORED = [900_101, 900_102];
const HOUR = 3_600_000;
const slug = (world: World, name: string) =>
  `o${name}${world.ids.member
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "")
    .slice(-9)}`.slice(0, 16);

let now = 0;

/** Two of the stack with games in the tables: nothing of them is asked of anybody. */
async function stored(world: World) {
  now ||= Date.now() - 30_000;
  const { db } = world;
  const at = (hours: number) => new Date(now - hours * HOUR).toISOString();
  await db.query('delete from deadlock_player where "accountId" = any($1)', [
    STORED,
  ]);
  await insert(
    db,
    "deadlock_player",
    STORED.map((accountId, i) => ({
      accountId,
      personaName: i ? null : 'Ann "q" 🎲',
      avatarUrl: "https://avatars.steamstatic.com/a_full.jpg",
      rankBadge: 63,
      lastSyncedAt: at(1),
      createdAt: at(999),
      updatedAt: at(1),
    })),
  );
  await insert(
    db,
    "deadlock_stack_member",
    STORED.map((accountId, sortOrder) => ({
      accountId,
      sortOrder,
      nickname: "n",
      createdAt: at(999),
      updatedAt: at(1),
    })),
  );
  const game = (
    accountId: number,
    matchId: number,
    hours: number,
    more: Record<string, unknown> = {},
  ) => ({
    accountId,
    matchId,
    heroId: 13,
    startedAt: at(hours),
    durationS: 1801,
    gameMode: 1,
    matchMode: 4,
    team: 0,
    won: matchId % 2 === 0,
    kills: 7,
    deaths: 3,
    assists: 11,
    netWorth: 41_003,
    lastHits: 120,
    denies: 7,
    heroLevel: 30,
    rankBadge: 63,
    rankDelta: 3,
    ...more,
  });
  const details = {
    playerDamage: 20_001,
    damageTaken: 15_000,
    healing: 900,
    objDamage: 3000,
    creepDamage: 1,
    neutralDamage: 2,
    shotsHit: 100,
    shotsMissed: 201,
    heroBulletsHit: 40,
    heroBulletsCrit: 7,
    mvpRank: 1,
    items: [1, 2],
    teamBadge: 63,
  };
  await insert(db, "deadlock_player_match", [
    game(STORED[0]!, 800_001, 50, { details }),
    game(STORED[1]!, 800_001, 50),
    game(STORED[0]!, 800_002, 400, { heroId: 7, matchMode: 1 }),
    game(STORED[0]!, 800_003, 2000, { gameMode: 4 }),
    game(STORED[0]!, 800_004, 6000, { matchMode: 2, abandonedS: 30 }),
  ]);
}

/** The member has no Steam sign-in, and somebody's builds that are copied or changed by nobody but their owner. */
async function builds(world: World) {
  const { db, ids } = world;
  const all = [ids.member, ids.other, ids.admin, ids.banned];
  await db.query(
    `delete from account where "providerId" = 'steam' and "userId" = any($1)`,
    [all],
  );
  await db.query("delete from deadlock_build where id like $1", [
    `${ids.member}-o-%`,
  ]);
  const build = (
    name: string,
    ownerId: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: `${ids.member}-o-${name}`,
    slug: slug(world, name),
    ownerId,
    heroId: 1,
    name: "o",
    phases: [],
    abilityOrder: [],
    visibility: "PRIVATE",
    createdAt: "2026-01-02T03:04:05.678Z",
    updatedAt: "2026-01-02T03:04:05.678Z",
    ...more,
  });
  await insert(db, "deadlock_build", [
    build("mine", ids.member),
    build("theirs", ids.other, { visibility: "PUBLIC" }),
    build("shut", ids.other),
    build("held", ids.member, { moderatedAt: "2026-01-02T03:04:05.678Z" }),
  ]);
}

const at = (path: string, queries: string[]) =>
  queries.map((query) => (query ? `${path}?${query}` : path));
const reading = (endpoint: string, paths: string[]): Case => ({
  endpoint,
  paths,
});
const own = (tail: string, names: string[]) => (world: World) => [
  ...names.map(
    (name) => `/api/deadlock/member-builds/${slug(world, name)}${tail}`,
  ),
  `/api/deadlock/member-builds/nothing00${tail}`,
];
const player = "/api/deadlock/players";

export const deadlockOutside: Domain = {
  name: "deadlock_outside",
  cases: [
    reading(
      "GET /api/deadlock/heroes",
      at("/api/deadlock/heroes", ["rank=x", "window=year", "rank=", "window="]),
    ),
    reading(
      "GET /api/deadlock/heroes/$heroId",
      ["abc", "1234567", "-1", "1?rank=x"].map(
        (id) => `/api/deadlock/heroes/${id}`,
      ),
    ),
    reading(
      "GET /api/deadlock/heroes/$heroId/abilities",
      ["abc", "1234567", "1.5"].map(
        (id) => `/api/deadlock/heroes/${id}/abilities`,
      ),
    ),
    reading(
      "GET /api/deadlock/items",
      at("/api/deadlock/items", ["hero=0", "hero=x", "rank=x", "hero=100001"]),
    ),
    reading(
      "GET /api/deadlock/builds",
      at("/api/deadlock/builds", [
        "sort=x",
        "lang=Klingon",
        "start=1201",
        "hero=0",
        `q=${"x".repeat(61)}`,
      ]),
    ),
    reading(
      "GET /api/deadlock/leaderboard",
      at("/api/deadlock/leaderboard", ["region=x", "hero=0", "region="]),
    ),
    reading(
      "GET /api/deadlock/lookup",
      at("/api/deadlock/lookup", ["", "q=", "q=%20", `q=${"x".repeat(201)}`]),
    ),
    reading(
      "GET /api/deadlock/matches/$matchId",
      ["abc", "1234567890123", "-1"].map((id) => `/api/deadlock/matches/${id}`),
    ),
    {
      endpoint: "GET /api/deadlock/players/$accountId",
      paths: [
        `${player}/${STORED[0]}`,
        `${player}/${STORED[1]}`,
        `${player}/0`,
        `${player}/x`,
        `${player}/99999999999`,
      ],
      before: stored,
      // The clock of the answer.
      unstable: ["generatedAt"],
    },
    {
      endpoint: "GET /api/deadlock/players/$accountId/matches",
      paths: [
        ...[
          "",
          "filter=all",
          "filter=matchmade",
          "filter=ranked",
          "filter=unranked",
          "filter=private",
          "hero=7",
        ],
        ...["offset=1", "offset=100000", "filter=x", "offset=-1", "hero=0"],
      ]
        .map((query) => `${player}/${STORED[0]}/matches?${query}`)
        .concat(`${player}/x/matches`),
      before: stored,
    },
    {
      endpoint: "GET /api/deadlock/stack",
      paths: ["/api/deadlock/stack"],
      before: stored,
      unstable: ["generatedAt"],
    },
    reading(
      "GET /api/deadlock/img",
      at("/api/deadlock/img", [
        "",
        "src=",
        `src=${"x".repeat(601)}`,
        ...[
          "x",
          "http://api.deadlock-api.com/a.png",
          "https://example.com/a.png",
          "https://127.0.0.1/a.png",
          "https://api.deadlock-api.com/panorama:%22%22",
        ].map((src) => `src=${encodeURIComponent(src)}`),
      ]),
    ),
    {
      endpoint: "POST /api/deadlock/advisor",
      paths: ["/api/deadlock/advisor"],
      bodies: [
        {},
        { question: "a" },
        { question: "ok", heroId: 0 },
        { question: "why", history: [{ role: "x", content: "" }] },
        { question: "why", locale: "EN" },
        { question: "why", heroId: null },
      ],
    },
    {
      // An admin's press would read the assets and ask a model.
      endpoint: "POST /api/deadlock/briefing",
      paths: ["/api/deadlock/briefing"],
      readers: ["nobody", "member", "other", "banned"],
    },
    {
      endpoint: "POST /api/deadlock/members",
      paths: ["/api/deadlock/members"],
      // `!!` is no id, no link and no name of a profile.
      bodies: [
        {},
        { account: "" },
        { account: "!!" },
        { account: "x".repeat(201) },
        { account: 1 },
      ],
    },
    {
      endpoint: "POST /api/deadlock/members/$accountId/sync",
      paths: [5, 0, 99_999_999_999, "x"].map(
        (id) => `/api/deadlock/members/${id}/sync`,
      ),
    },
    {
      endpoint: "POST /api/deadlock/my-builds",
      paths: ["/api/deadlock/my-builds"],
      bodies: [
        {},
        { draft: {} },
        {
          draft: {
            heroId: 0,
            name: "n",
            description: "",
            phases: [],
            abilityOrder: [],
          },
        },
        {
          draft: {
            heroId: 1,
            name: "n",
            description: "",
            phases: [{ name: "p", items: [] }],
            abilityOrder: [],
          },
        },
        {
          draft: {
            heroId: 1,
            name: "n",
            description: "",
            phases: [],
            abilityOrder: [],
          },
          visibility: "x",
        },
      ],
    },
    {
      // No draft, so no list of items is read. The names are too short to be screened.
      endpoint: "PATCH /api/deadlock/member-builds/$slug",
      paths: own("", ["mine", "theirs", "shut", "held"]),
      bodies: [
        {},
        { visibility: "x" },
        { visibility: "UNLISTED" },
        { visibility: "PRIVATE" },
        { draft: {} },
      ],
      before: builds,
      rows: () => [
        {
          text: "select slug, name, visibility from deadlock_build order by slug",
        },
      ],
    },
    {
      endpoint: "POST /api/deadlock/member-builds/$slug/fork",
      paths: own("/fork", ["shut", "held"]),
      before: builds,
    },
    {
      endpoint: "POST /api/deadlock/my-builds/import",
      paths: ["/api/deadlock/my-builds/import"],
      bodies: (world) => [
        {},
        { input: "" },
        { input: "???" },
        { input: "DLB1.x" },
        { input: "/deadlock/b/nothing00" },
        { input: `/deadlock/b/${slug(world, "shut")}` },
        { input: `/deadlock/b/${slug(world, "held")}` },
      ],
      before: builds,
    },
    {
      endpoint: "GET /api/deadlock/my-builds/game",
      paths: ["/api/deadlock/my-builds/game"],
      before: builds,
    },
  ],
};
