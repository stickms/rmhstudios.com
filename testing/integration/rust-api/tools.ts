import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;
/** Fixed moments far ahead, so that both sides have the same rows. */
const soon = (minutes: number) =>
  new Date(Date.UTC(2031, 0, 1) + minutes * 60_000);
const OLD = "2026-01-02T03:04:05.678Z";

const RESULT = {
  view: { xMin: -10, xMax: 10, yMin: -1.5, yMax: 1e21 },
  series: [
    {
      expression: "sin(x)",
      points: [
        [0, 0],
        [0.1, null],
      ],
    },
  ],
  notes: 'é "q" 👍',
  extra: "dropped",
};
const WEBHOOK = `https://discord.com/api/webhooks/123456789012345/${"a".repeat(68)}`;

const TABLES = [
  "study_plan",
  "calc_notebook",
  "calc_graph",
  "dev_recipe",
  "study_buddy_request",
  "rmhstudy_session",
  "rmhstudy_profile",
];

/** The rows of the member and the other, as every write finds them. */
async function reset(world: World) {
  const { db, ids } = world;
  const two = [ids.member, ids.other, ids.admin, ids.banned];
  await db.query(
    'delete from study_buddy_match where "userAId" = any($1) or "userBId" = any($1)',
    [two],
  );
  for (const table of TABLES)
    await db.query(`delete from ${table} where "userId" = any($1)`, [two]);
  const mine = { userId: ids.member };
  await insert(db, "study_plan", [
    ...["p1", "p2"].map((name, i) => ({
      id: at(world, name),
      ...mine,
      title: `Exam ${name} "é"`,
      examDate: "2026-05-05",
      topics: [{ id: "t", name: "Algebra", hours: 2.5, confidence: 0.5 }],
      hoursByWeekday: [0, 1, 2, 3, 4, 5, 16],
      createdAt: OLD,
      updatedAt: `2026-01-0${i + 1}T00:00:00.000Z`,
    })),
  ]);
  await insert(db, "calc_notebook", [
    {
      id: at(world, "n1"),
      ...mine,
      title: "One",
      body: "a\nb 👍",
      createdAt: OLD,
      updatedAt: OLD,
    },
  ]);
  await insert(db, "calc_graph", [
    {
      id: at(world, "g1"),
      ...mine,
      title: "Waves",
      functions: ["sin(x)", "x^2"],
      domainMin: -1,
      domainMax: 0.1,
      result: RESULT,
      createdAt: OLD,
      updatedAt: OLD,
    },
    {
      id: at(world, "g2"),
      ...mine,
      title: "Broken",
      functions: null,
      result: { view: 1 },
      createdAt: OLD,
      updatedAt: "2025-01-01T00:00:00.000Z",
    },
  ]);
  await insert(db, "dev_recipe", [
    {
      id: at(world, "r1"),
      ...mine,
      name: "R",
      trigger: "new_follower",
      action: "dm_self",
      enabled: false,
      lastError: "old",
      lastCheckedAt: OLD,
      createdAt: OLD,
    },
  ]);
  const request = (name: string, more: Record<string, unknown>) => ({
    id: at(world, name),
    ...mine,
    subjectKey: "preset:math",
    subject: "Math",
    lengthMin: 25,
    mode: "slot",
    startsAt: soon(60),
    expiresAt: soon(65),
    createdAt: OLD,
    ...more,
  });
  await insert(db, "study_buddy_request", [
    request("b1", {}),
    request("b2", { startsAt: soon(30), mode: "now" }),
    request("lapsed", { expiresAt: OLD }),
    request("theirs", { userId: ids.other }),
  ]);
  const match = (name: string, a: string, b: string, minutes: number) => ({
    id: at(world, name),
    roomCode: `${name}${ids.member.slice(-6)}`.slice(0, 8),
    subject: "Math",
    lengthMin: 50,
    startsAt: "2030-01-01T00:00:00.000Z",
    endsAt: soon(minutes),
    userAId: a,
    userBId: b,
    createdAt: OLD,
  });
  await insert(db, "study_buddy_match", [
    match("m1", ids.member, ids.other, 100),
    match("m2", ids.admin, ids.member, 200),
    match("over", ids.member, ids.other, -1),
  ]);
  await insert(db, "rmhstudy_profile", [
    { id: at(world, "pr"), ...mine, weeklyGoalMinutes: 60, updatedAt: OLD },
  ]);
  await insert(
    db,
    "rmhstudy_session",
    Array.from({ length: 23 }, (_, i) => ({
      id: at(world, `s${String(i).padStart(2, "0")}`),
      profileId: at(world, "pr"),
      ...mine,
      roomId: i % 2 ? "ROOM" : null,
      focusTimeMs: i * 30_000,
      breakTimeMs: 90_000,
      sessionsInRun: i,
      startedAt: new Date(
        Date.UTC(2026, 0, 1, 0, Math.floor(i / 2)),
      ).toISOString(),
    })),
  );
}

const rows =
  (...queries: string[]) =>
  ({ ids }: World) =>
    queries.map((text) => ({
      text,
      values: [[ids.member, ids.other, ids.admin, ids.banned]],
    }));

const PLANS = rows(
  'select * from study_plan where "userId" = any($1) order by title, "examDate", id',
);
const NOTEBOOKS = rows(
  'select * from calc_notebook where "userId" = any($1) order by "userId", title, id',
);
const GRAPHS = rows(
  'select * from calc_graph where "userId" = any($1) order by "userId", title, id',
);
const RECIPES = rows(
  'select * from dev_recipe where "userId" = any($1) order by "userId", name, trigger, action',
);
const BUDDIES = rows(
  'select id, status from study_buddy_request where "userId" = any($1) order by id',
);
const GOALS = rows(
  'select "userId", "weeklyGoalMinutes" from rmhstudy_profile where "userId" = any($1) order by "userId"',
);

const write = (
  endpoint: string,
  paths: Case["paths"],
  bodies: unknown[] | undefined,
  read: Case["rows"],
): Case => ({
  endpoint,
  paths,
  ...(bodies ? { bodies } : {}),
  before: reset,
  rows: read,
});
const read = (endpoint: string, paths: Case["paths"]): Case => ({
  endpoint,
  paths,
  before: reset,
});

const one =
  (base: string, name: string, tail = "") =>
  (world: World) => [
    `${base}/${at(world, name)}${tail}`,
    `${base}/nothing${tail}`,
  ];

const plan = {
  title: " Finals ",
  examDate: "2026-06-30",
  topics: [{ id: "a", name: " Limits ", hours: 0.5, confidence: 1, more: 1 }],
  hoursByWeekday: [1, 2, 3, 4, 5, 6, 0.25],
};
const PLAN_BODIES = [
  plan,
  { ...plan, title: "  " },
  { ...plan, examDate: "2026-6-30" },
  { ...plan, topics: [] },
  { ...plan, topics: [{ ...plan.topics[0], hours: 201 }] },
  { ...plan, hoursByWeekday: [1] },
  {},
];
const note = { title: " N ", body: "" };
const NOTE_BODIES = [
  note,
  { title: "t".repeat(121), body: "x" },
  { title: "t", body: "x".repeat(10_001) },
  { title: "t" },
];
const graph = {
  title: " G ",
  functions: [" x "],
  domainMin: null,
  domainMax: null,
  result: RESULT,
};
const GRAPH_BODIES = [
  graph,
  { ...graph, domainMin: 1, domainMax: 1 },
  { ...graph, domainMin: 1 },
  { ...graph, functions: [] },
  { ...graph, result: { ...RESULT, series: [] } },
  { ...graph, result: { ...RESULT, view: { xMin: 0 } } },
  { ...graph, result: { ...RESULT, notes: null } },
];
const CHANGES = [
  { title: "Renamed" },
  { domainMin: 0, domainMax: 2 },
  { domainMin: null, domainMax: null },
  { domainMin: 1 },
  { functions: ["y"], result: RESULT },
  {},
  { other: 1 },
];
const recipe = { name: " r ", trigger: "new_follower", action: "dm_self" };
const RECIPE_BODIES = [
  recipe,
  { ...recipe, trigger: "new_pb" },
  { ...recipe, trigger: "new_pb", gameId: "nothing" },
  { ...recipe, trigger: "new_pb", gameId: "balatro" },
  { ...recipe, trigger: "price_below", itemId: "nothing", maxPrice: 5 },
  { ...recipe, trigger: "price_below", itemId: "x" },
  { ...recipe, action: "discord_webhook" },
  { ...recipe, action: "discord_webhook", discordUrl: WEBHOOK },
  { ...recipe, action: "discord_webhook", discordUrl: `${WEBHOOK}/x` },
  {
    ...recipe,
    action: "discord_webhook",
    discordUrl: WEBHOOK.replace("discord.com", "discord.com.evil.test"),
  },
  { ...recipe, discordUrl: null },
];

export const tools: Domain = {
  name: "tools",
  cases: [
    read("GET /api/study-plans", ["/api/study-plans"]),
    write("POST /api/study-plans", ["/api/study-plans"], PLAN_BODIES, PLANS),
    write(
      "PUT /api/study-plans/$id",
      one("/api/study-plans", "p1"),
      PLAN_BODIES,
      PLANS,
    ),
    write(
      "DELETE /api/study-plans/$id",
      one("/api/study-plans", "p1"),
      undefined,
      PLANS,
    ),
    read("GET /api/calc-notebooks", ["/api/calc-notebooks"]),
    write(
      "POST /api/calc-notebooks",
      ["/api/calc-notebooks"],
      NOTE_BODIES,
      NOTEBOOKS,
    ),
    write(
      "PUT /api/calc-notebooks/$id",
      one("/api/calc-notebooks", "n1"),
      NOTE_BODIES,
      NOTEBOOKS,
    ),
    write(
      "DELETE /api/calc-notebooks/$id",
      one("/api/calc-notebooks", "n1"),
      undefined,
      NOTEBOOKS,
    ),
    read("GET /api/rmhcalculator/graphs", ["/api/rmhcalculator/graphs"]),
    write(
      "POST /api/rmhcalculator/graphs",
      ["/api/rmhcalculator/graphs"],
      GRAPH_BODIES,
      GRAPHS,
    ),
    read("GET /api/rmhcalculator/graphs/$id", (world) => [
      ...one("/api/rmhcalculator/graphs", "g1")(world),
      `/api/rmhcalculator/graphs/${at(world, "g2")}`,
    ]),
    write(
      "PUT /api/rmhcalculator/graphs/$id",
      one("/api/rmhcalculator/graphs", "g1"),
      CHANGES,
      GRAPHS,
    ),
    write(
      "DELETE /api/rmhcalculator/graphs/$id",
      one("/api/rmhcalculator/graphs", "g1"),
      undefined,
      GRAPHS,
    ),
    write("POST /api/recipes", ["/api/recipes"], RECIPE_BODIES, RECIPES),
    write(
      "PATCH /api/recipes/$id",
      one("/api/recipes", "r1"),
      [{ enabled: true }, { enabled: false }, { enabled: 1 }],
      RECIPES,
    ),
    write(
      "DELETE /api/recipes/$id",
      one("/api/recipes", "r1"),
      undefined,
      RECIPES,
    ),
    write("GET /api/study-buddy", ["/api/study-buddy"], undefined, BUDDIES),
    write(
      "DELETE /api/study-buddy",
      (world) => [
        `/api/study-buddy?requestId=${at(world, "b1")}`,
        `/api/study-buddy?requestId=${at(world, "theirs")}`,
        "/api/study-buddy?requestId=",
        "/api/study-buddy",
      ],
      undefined,
      BUDDIES,
    ),
    read("GET /api/rmhstudy/history/sessions", (world) => [
      "/api/rmhstudy/history/sessions",
      `/api/rmhstudy/history/sessions?cursor=${Date.UTC(2026, 0, 1, 0, 1)}.${at(world, "s03")}`,
      "/api/rmhstudy/history/sessions?cursor=0.x",
      "/api/rmhstudy/history/sessions?cursor=x",
      "/api/rmhstudy/history/sessions?cursor=1.",
    ]),
    write(
      "PUT /api/rmhstudy/goal",
      ["/api/rmhstudy/goal"],
      [
        { minutes: 30 },
        { minutes: null },
        { minutes: 29 },
        { minutes: 3001 },
        { minutes: 30.5 },
        {},
      ],
      GOALS,
    ),
  ],
};
