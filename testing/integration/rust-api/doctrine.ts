import type { Case, Domain, Ids, World } from "./cases";
import { insert } from "./insert";
import { ago, put } from "./put";

const BASE = "/api/doctrine";
const everyone = (ids: Ids) => Object.values(ids);
/** The ids of seeded rows of this run. */
const at = (ids: Ids, name: string) => `${ids.member}-d-${name}`;
/** Rows that a write made are told apart from the seeded ones by their ids. */
const made = "id not like '%-d-%'";

/** Member PUBLIC, other OPERATOR, admin PUBLIC, banned INSIDER; nobody is recruited. */
async function tiers({ db, ids }: World) {
  const set = (id: string, tier: string) =>
    db.query(
      `update "user" set "doctrineTier" = $2, "doctrineTierChangedAt" = null, "doctrineRecruitedById" = null, "updatedAt" = '2026-01-01' where id = $1`,
      [id, tier],
    );
  await set(ids.member, "PUBLIC");
  await set(ids.other, "OPERATOR");
  await set(ids.admin, "PUBLIC");
  await set(ids.banned, "INSIDER");
}

/** What the writes of these cases made, for the five readers. */
async function clean({ db, ids }: World) {
  const users = everyone(ids);
  const run = (text: string, values: unknown[] = [users]) =>
    db.query(text, values);
  // The reputation the reads look at stays; what a write added to it goes.
  await run(
    `delete from doctrine_reputation_ledger where ${made} and "reputationId" in (select id from doctrine_reputation where "userId" = any($1))`,
  );
  await run(
    `delete from doctrine_reputation where "userId" = any($1) and ${made}`,
  );
  await run(
    `update doctrine_reputation set "totalXp" = 640, "currentStreak" = 2, "longestStreak" = 4, "lastActiveAt" = '2026-01-01' where id = $1`,
    [at(ids, "rep")],
  );
  await run(
    `update doctrine_reputation set "totalXp" = 15000, "currentStreak" = 0, "longestStreak" = 0, "lastActiveAt" = '2026-01-01' where id = any($1)`,
    [[at(ids, "rep-a"), at(ids, "rep-b")]],
  );
  await run(
    `delete from doctrine_puzzle_submission where "userId" = any($1) and ${made}`,
  );
  await run(`delete from doctrine_puzzle_replay where "userId" = any($1)`);
  await run(
    `delete from doctrine_reaction where "userId" = any($1) and ${made}`,
  );
  await run(
    `delete from doctrine_incident_report where "userId" = any($1) and ${made}`,
  );
  await run(
    `delete from doctrine_incident_event where ${made} and "incidentId" like '%-d-%'`,
    [],
  );
  await run(
    `delete from doctrine_incident where ${made} and "firstReporterId" = any($1)`,
  );
  await run(`delete from doctrine_disclosure where ${made}`, []);
  await run(
    `delete from doctrine_recruitment_code where "recruiterId" = any($1) and ${made}`,
  );
  await run('delete from admin_audit_log where "adminId" = any($1)');
  await run(
    `update doctrine_incident set status = 'ACTIVE', "resolvedAt" = null, narrative = 'It "broke" 👍' where id = $1`,
    [at(ids, "open")],
  );
  await run(
    `update doctrine_disclosure set status = 'CLASSIFIED', "teasedAt" = null, "disclosedAt" = null, "updatedAt" = '2026-01-01' where id = $1`,
    [at(ids, "classified")],
  );
  await run(
    `update doctrine_recruitment_code set uses = 0, "convertedIds" = null where id like $1`,
    [`${ids.member}-d-%`],
  );
}

const before: Case["before"] = async (world) => {
  await tiers(world);
  await clean(world);
};

/** Everything a write here may touch. Ids and times made now are told apart by the comparison. */
const rows: Case["rows"] = ({ ids }) => {
  const users = everyone(ids);
  const mine = (text: string) => ({ text, values: [users] });
  return [
    mine(
      `select "userId", "totalXp", "currentStreak", "longestStreak", "coalitionScore", "sahurCount", "lastActiveAt" from doctrine_reputation where "userId" = any($1) order by "userId"`,
    ),
    mine(
      `select r."userId", l.action, l."xpDelta", l.reason, l.metadata::text, l."createdAt" from doctrine_reputation_ledger l join doctrine_reputation r on r.id = l."reputationId" where r."userId" = any($1) and l.id not like '%-d-%' order by r."userId", l.action, l."xpDelta", l.metadata::text`,
    ),
    mine(
      `select "puzzleId", "userId", answer::text, "timeMs", attempts, correct, score from doctrine_puzzle_submission where "userId" = any($1) order by "userId", "puzzleId"`,
    ),
    mine(
      `select "userId", mode, seed, difficulty, answer::text, "timeMs", attempts, correct, score from doctrine_puzzle_replay where "userId" = any($1) order by "userId", seed`,
    ),
    mine(
      `select "userId", reaction, "safehouseId", "disclosureId", "incidentId" from doctrine_reaction where "userId" = any($1) order by "userId", "safehouseId", "disclosureId", "incidentId"`,
    ),
    // The codename is drawn by lot.
    mine(
      `select severity, title, narrative, status, "firstReporterId", "postmortemId", "resolvedAt", codename ~ '^[A-Z][a-z]+ [A-Z][a-z]+$' as named from doctrine_incident where "firstReporterId" = any($1) or id like '%-d-%' order by title, narrative`,
    ),
    {
      text: `select case when e."incidentId" like '%-d-%' then e."incidentId" end as incident, e.type, regexp_replace(e.message, '"[A-Z][a-z]+ [A-Z][a-z]+"', '"x"') as message from doctrine_incident_event e where e.id not like '%-d-%' order by e.type, message`,
    },
    mine(
      `select case when "incidentId" like '%-d-%' then "incidentId" end as incident, "userId", message from doctrine_incident_report where "userId" = any($1) order by "userId", message`,
    ),
    {
      text: `select codename, "publicTitle", content, narrative, "minTierTeaser", status, "scheduledAt", "teasedAt", "disclosedAt", "mediaUrls", "updatedAt" from doctrine_disclosure order by codename, "publicTitle"`,
    },
    mine(
      `select "recruiterId", case when id like '%-d-%' then code end as code, length(code) as letters, code ~ '^[A-Za-z0-9_-]+$' as plain, "personalMessage", "targetSkills", uses, "maxUses", "convertedIds", round(extract(epoch from "expiresAt" - now()) / 86400) as days from doctrine_recruitment_code where "recruiterId" = any($1) order by "recruiterId", "personalMessage", "maxUses"`,
    ),
    mine(
      `select id, "doctrineTier", "doctrineTierChangedAt", "doctrineRecruitedById", "updatedAt" > now() - interval '5 seconds' as touched from "user" where id = any($1) order by id`,
    ),
    mine(
      `select "adminId", action, "targetType", case when "targetId" like 'c%' and length("targetId") = 25 then 'new' else "targetId" end as target, detail from admin_audit_log where "adminId" = any($1) order by action, detail, target`,
    ),
  ];
};

async function seed(world: World) {
  const { db, ids } = world;
  const id = (name: string) => at(ids, name);
  const now = new Date();
  // A puzzle is one a day and mode, so what an earlier run left goes. The database is thrown away.
  await db.query(
    "truncate doctrine_puzzle, doctrine_incident, doctrine_disclosure, doctrine_safehouse_content, doctrine_recruitment_code cascade",
  );
  await tiers(world);
  await insert(db, "doctrine_reputation", [
    {
      id: id("rep"),
      userId: ids.member,
      totalXp: 640,
      currentStreak: 2,
      longestStreak: 4,
      lastActiveAt: "2026-01-01",
      coalitionScore: 1.15,
      sahurCount: 1,
    },
    // Two of one total: the id decides.
    { id: id("rep-b"), userId: ids.other, totalXp: 15000 },
    { id: id("rep-a"), userId: ids.banned, totalXp: 15000 },
  ]);
  const actions = [
    "PUZZLE_SOLVE",
    "PUZZLE_SOLVE_STREAK_BONUS",
    "WEEKLY_DECAY",
    "INCIDENT_REACTION",
    "RETIRED_ACTION",
  ];
  await insert(
    db,
    "doctrine_reputation_ledger",
    Array.from({ length: 75 }, (_, n) => ({
      id: id(`led${String(n).padStart(2, "0")}`),
      reputationId: id("rep"),
      action: actions[n % actions.length],
      xpDelta: n % 5 === 2 ? -7 : n % 5 === 4 ? 0 : 3 + (n % 4),
      reason: "secret",
      metadata: { secret: n },
      // Two at one moment, over some 170 days.
      createdAt: new Date(
        Math.floor(Date.now() / 3_600_000) * 3_600_000 -
          Math.floor(n / 2) * 112 * 3_600_000,
      ),
    })),
  );
  const puzzle = (
    name: string,
    mode: string,
    date: string,
    data: object,
    more: object = {},
  ) => ({
    id: id(name),
    mode,
    date,
    seed: 7,
    data,
    difficulty: 2,
    resetsAt: "2099-01-01",
    isSahur: false,
    ...more,
  });
  await insert(db, "doctrine_puzzle", [
    puzzle("alibi", "ALIBI", "2026-01-05", { solution: "Eve", suspects: [] }),
    puzzle("spectrum", "SPECTRUM", "2026-01-05", {
      low: "Cold",
      high: "Hot",
      solution: ["a", "b"],
    }),
    puzzle("chain", "CHAINLINK", "2026-01-05", { chain: ["a", "b", "c"] }),
    puzzle(
      "over",
      "OUTCAST",
      "2026-01-05",
      { outcast: "x" },
      {
        resetsAt: "2026-01-06",
      },
    ),
    puzzle(
      "sahur",
      "SAHUR_SPECIAL",
      "2026-01-05",
      { generated: true },
      {
        isSahur: true,
      },
    ),
    // The day after, for the streak; and a board.
    puzzle("next", "IMPOSTOR", "2026-01-06", { impostor: "epoch" }),
    puzzle("done", "ALIBI", "2026-01-04", { solution: "Bob" }),
  ]);
  const solved = (
    name: string,
    of: string,
    userId: string,
    score: number,
    correct = true,
  ) => ({
    id: id(name),
    puzzleId: id(of),
    userId,
    answer: "x",
    timeMs: 1000,
    attempts: 1,
    correct,
    score,
  });
  await insert(db, "doctrine_puzzle_submission", [
    solved("s-yesterday", "done", ids.member, 300),
    solved("s2", "next", ids.other, 500),
    solved("s1", "next", ids.admin, 500),
    solved("s3", "next", ids.banned, 900),
    solved("s4", "done", ids.other, 100, false),
  ]);
  const incident = (name: string, more: object) => ({
    id: id(name),
    codename: "Silent Storm",
    severity: "CRITICAL",
    title: `${name} of ${ids.member} 100%_\\`,
    narrative: 'It "broke" 👍',
    status: "ACTIVE",
    createdAt: ago(2),
    ...more,
  });
  await insert(db, "doctrine_incident", [
    incident("open", { createdAt: ago(1) }),
    incident("resolved", { status: "RESOLVED", resolvedAt: ago(0, 60) }),
    incident("quiet", {
      createdAt: ago(3),
      firstReporterId: ids.other,
      postmortemId: "p",
    }),
  ]);
  await insert(db, "doctrine_incident_event", [
    ...["b", "a", "c"].map((n, i) => ({
      id: id(`e${n}`),
      incidentId: id(i === 2 ? "resolved" : "open"),
      type: "update",
      message: `event ${n}`,
      createdAt: ago(0, 10 - i),
    })),
  ]);
  await insert(db, "doctrine_incident_report", [
    ...[ids.member, ids.other, ids.banned].map((userId, n) => ({
      id: id(`r${n}`),
      incidentId: id("open"),
      userId,
      message: `report ${n} <b>`,
      createdAt: ago(0, 30 - n),
    })),
  ]);
  const content = (
    name: string,
    minTier: string,
    days: number | null,
    more: object = {},
  ) => ({
    id: id(name),
    type: "DEV_LOG",
    title: name,
    body: "body",
    minTier,
    authorId: ids.admin,
    publishedAt: days === null ? null : new Date(Date.UTC(2026, 0, days)),
    updatedAt: now,
    ...more,
  });
  await insert(db, "doctrine_safehouse_content", [
    content("c1", "PUBLIC", 9, { mediaUrls: ["/a.png"] }),
    content("c2", "PUBLIC", 8),
    content("c3", "INSIDER", 8),
    content("c4", "OPERATOR", 7),
    content("c5", "PUBLIC", 6),
    content("unpublished", "PUBLIC", null),
    content("odd", "NOBODY", 5),
  ]);
  const disclosure = (name: string, status: string, n: number) => ({
    id: id(name),
    codename: `Code ${name}`,
    publicTitle: `Title ${name}`,
    content: "content",
    narrative: "narrative",
    status,
    mediaUrls: n % 2 ? ["/m.png"] : null,
    createdAt: new Date(Date.UTC(2026, 0, n)),
    updatedAt: "2026-01-01",
  });
  await insert(db, "doctrine_disclosure", [
    disclosure("classified", "CLASSIFIED", 1),
    disclosure("teased", "TEASED", 2),
    disclosure("disclosed", "DISCLOSED", 3),
    disclosure("archived", "ARCHIVED", 4),
  ]);
  const kinds = ["FIRE", "BASED", "MID", "CRINGE", "TRASH", "TUNG"];
  const voters = Array.from({ length: 14 }, (_, n) => `${ids.member}-v${n}`);
  await put(
    world,
    "user",
    voters.map((voter) => ({
      id: voter,
      name: voter,
      email: `${voter}@example.test`,
      updatedAt: now,
    })),
  );
  await insert(
    db,
    "doctrine_reaction",
    voters.flatMap((userId, n) =>
      (
        [
          ["safehouseId", "c1"],
          ["disclosureId", "disclosed"],
          ["incidentId", "open"],
        ] as const
      ).map(([column, target], k) => ({
        id: id(`v${n}-${k}`),
        userId,
        reaction: kinds[(n * (k + 1)) % 6],
        [column]: id(target),
        createdAt: ago(0, 5),
      })),
    ),
  );
  await insert(db, "doctrine_recruitment_code", [
    ...(
      [
        ["good", ids.other, {}],
        ["mine", ids.member, {}],
        ["over", ids.other, { expiresAt: "2026-01-01" }],
        ["full", ids.other, { uses: 2, maxUses: 2 }],
      ] as const
    ).map(([name, recruiterId, more]) => ({
      id: id(name),
      code: id(name),
      recruiterId,
      personalMessage: `Join "${name}"`,
      expiresAt: "2099-01-01",
      ...more,
    })),
  ]);
  return {};
}

const read = (
  endpoint: string,
  queries: string[],
  more: Partial<Case> = {},
): Case => ({
  endpoint: `GET ${BASE}${endpoint}`,
  paths: queries.map((query) => `${BASE}${endpoint}${query}`),
  before: tiers,
  fresh: true,
  ...more,
});
const write = (
  method: string,
  endpoint: string,
  bodies: Case["bodies"],
): Case => ({
  endpoint: `${method} ${BASE}${endpoint}`,
  paths: [`${BASE}${endpoint}`],
  bodies,
  before,
  rows,
  fresh: true,
});

const token = (ms: number | string, id: string) =>
  Buffer.from(`${ms}.${id}`).toString("base64url");

const reads: Case[] = [
  read("/reputation", [""], { unstable: ["lastActiveAt"] }),
  read("/reputation/leaderboard", ["", "?limit=2", "?limit=0", "?limit=x"]),
  {
    ...read("/reputation/ledger", []),
    paths: ({ ids }) =>
      [
        "",
        `?cursor=${token(Date.now(), "z")}`,
        `?cursor=${token(Date.now() - 20 * 86_400_000, at(ids, "led10"))}`,
        `?cursor=${token(0, "x")}`,
        `?cursor=${token("1e3", "x")}`,
        `?cursor=${token("x", "x")}`,
        `?cursor=${token(5, "")}`,
        `?cursor=${token(-1, "x")}`,
        `?cursor=${token(5, "y".repeat(65))}`,
        `?cursor=${Buffer.from(`${Date.now()}.z`).toString("base64")}`,
        "?cursor=",
        "?cursor=!!",
        "?cursor=a",
        `?cursor=${"a".repeat(201)}`,
      ].map((query) => `${BASE}/reputation/ledger${query}`),
  },
  read(
    "/reputation/activity",
    [
      "",
      "?tz=",
      "?tz=UTC",
      "?tz=Pacific/Kiritimati",
      "?tz=america/new_york",
      "?tz=Asia/Kolkata",
      `?tz=${"x".repeat(65)}`,
    ],
    {
      nodes: () =>
        ["?tz=Nowhere/Here", "?tz=%2B05:30"].map(
          (query) => `${BASE}/reputation/activity${query}`,
        ),
    },
  ),
  read("/incidents", ["", "?limit=1", "?limit=100", "?limit=x"], {
    anyOrder: ["reactions"],
  }),
  {
    ...read("/incidents/$id", [], { anyOrder: ["reactions"] }),
    paths: ({ ids }) =>
      [at(ids, "open"), at(ids, "resolved"), at(ids, "quiet"), "nothing"].map(
        (id) => `${BASE}/incidents/${id}`,
      ),
  },
  read("/puzzles/today", [""], {
    fresh: false,
    before: undefined,
    anyOrder: [""],
  }),
  read(
    "/puzzles/leaderboard",
    [
      "?date=2026-01-06&mode=IMPOSTOR",
      "?date=2026-01-06&mode=IMPOSTOR&limit=2",
      "?date=2026-01-04",
      "?mode=ALIBI",
      "",
      "?date=2026-02-31",
      "?mode=NOPE",
    ],
    { nodes: () => [`${BASE}/puzzles/leaderboard?date=x`] },
  ),
  // What it makes is drawn by lot: the generator has its own test.
  read("/puzzles/replay", ["?mode=nothing", "", "?mode=ALIB"]),
  {
    ...read("/safehouse/content", []),
    before: async (world) => {
      await tiers(world);
      await world.db.query(
        'delete from doctrine_access_log where "userId" = any($1)',
        [everyone(world.ids)],
      );
    },
    rows: ({ ids }) => [
      {
        text: 'select "userId", "contentId" from doctrine_access_log where "userId" = any($1) order by 1, 2',
        values: [everyone(ids)],
      },
    ],
    paths: ({ ids }) =>
      [
        "",
        "?limit=2",
        `?limit=2&cursor=${at(ids, "c2")}`,
        `?cursor=${at(ids, "c1")}`,
        `?cursor=${at(ids, "c4")}`,
        `?cursor=${at(ids, "unpublished")}`,
        `?cursor=${at(ids, "odd")}`,
        "?cursor=nothing",
        "?cursor=",
      ].map((query) => `${BASE}/safehouse/content${query}`),
  },
  read("/safehouse/disclosures", [""]),
  read(
    "/sahur/status",
    [
      "",
      "?timezone=Asia/Tokyo",
      "?timezone=asia/kolkata",
      "?timezone=UTC",
      "?timezone=",
    ],
    {
      unstable: ["minutesRemaining"],
      nodes: () => [`${BASE}/sahur/status?timezone=Nowhere`],
    },
  ),
];

const writes: Case[] = [
  write("POST", "/incidents", ({ ids }) => [
    { title: `open of ${ids.member}`, message: "again", severity: "CRITICAL" },
    { title: "QUIET of", message: "seen it" },
    { title: `Nothing like it ${ids.member}`, message: "new 👍" },
    {
      title: `Other ${ids.member} 👍👍👍`,
      message: "new",
      severity: "CATASTROPHIC",
    },
    { title: "t", message: "" },
    { title: 1, message: "m" },
    { title: "t" },
    "5",
  ]),
  write("POST", "/reactions", ({ ids }) => [
    { reaction: "FIRE", incidentId: at(ids, "open") },
    { reaction: "TUNG", safehouseId: at(ids, "c1"), incidentId: "" },
    { reaction: "MID", disclosureId: at(ids, "disclosed") },
    { reaction: "fire", incidentId: at(ids, "open") },
    { reaction: "FIRE" },
    {
      reaction: "FIRE",
      incidentId: at(ids, "open"),
      safehouseId: at(ids, "c1"),
    },
    { reaction: "FIRE", incidentId: "nothing" },
    { reaction: "FIRE", safehouseId: 5 },
  ]),
  write("PATCH", "/admin/incidents", ({ ids }) => [
    { id: at(ids, "open"), narrative: "Told", status: "RESOLVED" },
    { id: at(ids, "open"), timelineMessage: "Still", status: "MITIGATED" },
    { id: at(ids, "open"), status: "nope" },
    { id: at(ids, "open"), status: 4 },
    { id: "nothing" },
    { id: "nothing", status: "ACTIVE" },
    { id: "nothing", timelineMessage: "x" },
    { id: "nothing", narrative: "x" },
    { id: "" },
    {},
  ]),
  write("POST", "/puzzles/submit", ({ ids }) =>
    [
      ["alibi", "Eve", 4000],
      ["alibi", "Bob", 0],
      ["spectrum", ["a", "b"], 2_147_483_647],
      ["spectrum", ["b", "a"], 10],
      ["chain", ["a", "a", "c"], 1234],
      ["chain", "abc", 1],
      ["next", "epoch", 99999],
      ["over", "x", 1],
      ["sahur", "x", 1],
      ["done", "Bob", 1],
    ]
      .map(
        ([name, answer, timeMs]) =>
          ({
            puzzleId: at(ids, name as string),
            answer,
            timeMs,
            attempts: 2,
          }) as unknown,
      )
      .concat([
        { puzzleId: at(ids, "alibi"), timeMs: 1, attempts: 1 },
        { puzzleId: at(ids, "alibi"), answer: null, timeMs: 1, attempts: 1 },
        { puzzleId: "nothing", answer: 1, timeMs: 1, attempts: 1 },
        { puzzleId: at(ids, "alibi"), answer: 1, timeMs: -1, attempts: 1 },
        { puzzleId: at(ids, "alibi"), answer: 1, timeMs: 1.5, attempts: 1 },
        { puzzleId: at(ids, "alibi"), answer: 1, timeMs: 1, attempts: 0 },
        { puzzleId: "", answer: 1, timeMs: 1, attempts: 1 },
      ]),
  ),
  {
    ...write("POST", "/puzzles/replay", ({ ids }) => [
      { puzzleId: at(ids, "rp"), answer: "Eve", timeMs: 4000, attempts: 1 },
      { puzzleId: at(ids, "rp"), answer: { a: [1] }, timeMs: 1, attempts: 3 },
      { puzzleId: at(ids, "rp"), answer: null, timeMs: 1, attempts: 1 },
      { puzzleId: at(ids, "rp"), timeMs: 1, attempts: 1 },
      { puzzleId: at(ids, "rp-done"), answer: "Eve", timeMs: 1, attempts: 1 },
      { puzzleId: "nothing", answer: 1, timeMs: 1, attempts: 1 },
      { puzzleId: at(ids, "rp"), timeMs: "1", attempts: 1 },
    ]),
    before: async (world) => {
      await before(world);
      const { db, ids } = world;
      const replay = (name: string, answer: unknown) => ({
        id: at(ids, name),
        userId: ids.member,
        mode: "ALIBI",
        seed: name.length,
        data: { solution: "Eve" },
        difficulty: 3,
        answer,
      });
      await insert(db, "doctrine_puzzle_replay", [
        replay("rp", null),
        replay("rp-done", "Bob"),
      ]);
    },
  },
  write("POST", "/admin/disclosures", [
    { codename: "N", publicTitle: "T", content: "C", narrative: "R" },
    {
      codename: 'Q "👍"',
      publicTitle: "T",
      content: "C",
      narrative: "R",
      minTierTeaser: "INSIDER",
      scheduledAt: "2027-03-04T05:06:07.008Z",
      mediaUrls: ["/a.png", "b,{c}"],
    },
    {
      codename: 7,
      publicTitle: true,
      content: "C",
      narrative: "R",
      minTierTeaser: null,
      scheduledAt: 0,
      mediaUrls: null,
    },
    { codename: "N", publicTitle: "T", content: "C" },
    { codename: "", publicTitle: "T", content: "C", narrative: "R" },
  ]),
  write("PATCH", "/admin/disclosures", ({ ids }) => [
    { id: at(ids, "classified"), status: "TEASED" },
    { id: at(ids, "classified"), status: "DISCLOSED" },
    { id: at(ids, "classified"), status: "ARCHIVED" },
    { id: at(ids, "classified"), status: "nope" },
    { id: "nothing", status: "TEASED" },
    { status: "TEASED" },
  ]),
  write("POST", "/admin/tiers", ({ ids }) => [
    { userId: ids.member, tier: "OPERATOR" },
    { userId: ids.admin, tier: "INSIDER" },
    { userId: ids.other, tier: "PUBLIC" },
    { userId: ids.member, tier: "GOD" },
    { userId: "nothing", tier: "PUBLIC" },
    { userId: 5, tier: "PUBLIC" },
    { tier: "PUBLIC" },
  ]),
  write("POST", "/recruitment/create", [
    { personalMessage: "Come", targetSkills: ["a", "b"], maxUses: 3 },
    {
      personalMessage: `${"é".repeat(499)}👍`,
      targetSkills: Array.from({ length: 12 }, (_, n) => `s${n}`),
      maxUses: 100,
    },
    { personalMessage: "m", targetSkills: "no", maxUses: "3" },
    { personalMessage: "n", targetSkills: [1, null], maxUses: -2 },
    { personalMessage: "o", maxUses: 2.5 },
    { personalMessage: "" },
    { personalMessage: 5 },
  ]),
  write("POST", "/recruitment/redeem", ({ ids }) => [
    { code: at(ids, "good") },
    { code: at(ids, "mine") },
    { code: at(ids, "over") },
    { code: at(ids, "full") },
    { code: "nothing" },
    { code: 1 },
    {},
  ]),
];

// The code and its end are made anew by each server.
writes.find((one) => one.endpoint.endsWith("recruitment/create"))!.unstable = [
  "code",
  "expiresAt",
];

export const doctrine: Domain = {
  name: "doctrine",
  seed,
  cases: [...reads, ...writes],
};
