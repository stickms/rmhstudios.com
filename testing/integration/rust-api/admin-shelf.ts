/** The desk's albums, keys, bots, census, puzzles, balance, supply, a Log's deletion and context notes. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-sh-${name}`.slice(-38);
const short = ({ ids }: World) => ids.member.slice(-6).toLowerCase();
const at = (n: number, hour = 0) =>
  new Date(Date.UTC(2026, 0, n, hour)).toISOString();
/** So many hours ago, on the hour. */
const hoursAgo = (n: number, minutes = 0) =>
  new Date(
    Math.floor(Date.now() / 3_600_000) * 3_600_000 -
      n * 3_600_000 +
      minutes * 60_000,
  ).toISOString();
/** A day of New York's calendar, so many after today. */
const puzzleDay = (n: number) => {
  const today = new Intl.DateTimeFormat("en-CA", {
    timeZone: "America/New_York",
  }).format(new Date());
  return new Date(Date.parse(`${today}T12:00:00Z`) + n * 86_400_000)
    .toISOString()
    .slice(0, 10);
};

const audit = (world: World) => ({
  text: `select "adminId", action, "targetType", detail from admin_audit_log
    where "adminId" = $1 and "createdAt" > '2026-06-01' and action ~ '^(album|blog|bot|census)'
    order by action, detail`,
  values: [world.ids.admin],
});
const forgetAudit = ({ db, ids }: World) =>
  db.query(
    `delete from admin_audit_log where "adminId" = $1 and action ~ '^(album|blog|bot|census)'`,
    [ids.admin],
  );

async function albums(world: World) {
  const { db } = world;
  await db.query("delete from album");
  await insert(
    db,
    "album",
    ["b", "a", "c"].map((name, n) => ({
      id: id(world, name),
      slug: name === "a" ? "case-title" : name,
      title: `Album ${name} é`,
      description: n ? 'd "q"' : "",
      position: n === 2 ? 1 : n,
      createdAt: at(1 + n),
      updatedAt: at(1),
    })),
  );
  await insert(
    db,
    "album_slide",
    [0, 1, 2].map((n) => ({
      id: id(world, `slide${n}`),
      albumId: id(world, "b"),
      type: n ? "image" : "video",
      position: 2 - n,
      srcKey: `albums/x/${n}-src.webp`,
      thumbKey: `albums/x/${n}-thumb.webp`,
      createdAt: at(1),
    })),
  );
  await forgetAudit(world);
}

const albumRows = (world: World) => [
  {
    text: "select slug, title, description, position from album order by slug",
  },
  { text: 'select id, "albumId", position from album_slide order by id' },
  audit(world),
];

async function keys(world: World) {
  const { db, ids } = world;
  await db.query("delete from developer_api_key");
  await db.query("delete from webhook_endpoint");
  const day = (n: number) =>
    new Date(Date.now() - n * 86_400_000).toISOString().slice(0, 10);
  await insert(
    db,
    "developer_api_key",
    Array.from({ length: 56 }, (_, n) => ({
      id: `key-${short(world)}-${String(n).padStart(2, "0")}`,
      userId: n % 2 ? ids.member : ids.other,
      name: `Key ${n} é`,
      prefix: "rmh_",
      lastFour: n ? "abcd" : null,
      hashedKey: `hash-${short(world)}-${n}`,
      scopes: n % 3 ? ["read"] : null,
      allowedCidrs: n === 2 ? ["10.0.0.0/8", "::1/128"] : [],
      testMode: n === 3,
      createdAt: at(1),
      revokedAt: n === 4 ? at(2) : null,
      suspendedAt: n === 5 ? at(2) : null,
      suspendReason: n === 5 ? "a reason" : null,
      expiresAt: n === 6 || n === 5 ? at(3) : n === 7 ? "2099-01-01" : null,
      adminRateLimitPerMinute: n === 2 ? 5 : null,
    })),
  );
  const used = [1, 2, 5, 6, 9, 10];
  await insert(
    db,
    "api_usage_daily",
    used.flatMap((key, n) =>
      [0, 3, 9].map((back) => ({
        id: id(world, `use${key}-${back}`),
        keyId: `key-${short(world)}-${String(key).padStart(2, "0")}`,
        day: day(back).replaceAll("-", ""),
        requests: 10,
        units: key === 9 ? 20 : n + 1,
        clientErrors: key === 1 ? 5 : 1,
        serverErrors: key === 2 ? 3 : 0,
        updatedAt: at(1),
      })),
    ),
  );
  await insert(db, "api_key_refusal_daily", [
    { keyId: `key-${short(world)}-01`, day: day(1), count: 4 },
    { keyId: `key-${short(world)}-01`, day: day(2), count: 2 },
  ]);
  await insert(
    db,
    "webhook_endpoint",
    [true, true, false].map((enabled, n) => ({
      id: id(world, `hook${n}`),
      userId: ids.member,
      url: `https://example.com/${n}`,
      secret: "s",
      enabled,
      failureCount: n === 2 ? 3 : 0,
      updatedAt: at(1),
    })),
  );
}

async function bots(world: World) {
  const { db, ids } = world;
  await db.query("delete from bot_worker_settings");
  await db.query("delete from exchange_bot_trader");
  await db.query(
    `update "user" set "isBot" = true, "botPersona" = $2, "botLastPostAt" = $3 where id = $1`,
    [ids.other, "THEME: x.\nACTIVITY: very online", at(5)],
  );
  await insert(db, "exchange_bot_trader", [
    {
      botId: ids.other,
      tier: "sloppy",
      liquidity: true,
      poster: false,
      persona: false,
      strategyKind: "momentum",
      equity: "101234.50",
      ordersDay: new Date().toISOString().slice(0, 10),
      ordersToday: 3,
      strategyAt: at(2),
      createdAt: at(1),
    },
  ]);
  await forgetAudit(world);
}

/** The other reader is a bot only for these cases. */
const unbot = (world: World) =>
  world.db.query(`update "user" set "isBot" = false where id = $1`, [
    world.ids.other,
  ]);

async function saved(world: World) {
  await bots(world);
  await insert(world.db, "bot_worker_settings", [
    {
      id: "default",
      targetBotCount: 5000,
      postRateMultiplier: 2.5,
      tradersEnabled: true,
      traderSharePct: 900,
      traderTierSloppyPct: 10,
      traderLlmDay: new Date().toISOString().slice(0, 10),
      traderLlmCalls: 7,
      updatedAt: at(3),
    },
  ]);
}

const botRows = (world: World) => [
  {
    text: `select "targetBotCount", "createBatch", "createIntervalMin", "postRateMultiplier", "maxPostsPerTick",
      "tradersEnabled", "traderSharePct", "traderPersonas", "traderLlmCallsPerDay", "updatedById"
      from bot_worker_settings`,
  },
  audit(world),
];

const knobs = {
  targetBotCount: 30,
  createBatch: 7,
  createIntervalMin: 90,
  postRateMultiplier: 1.5,
  maxPostsPerTick: 8,
};
const trading = {
  enabled: true,
  sharePct: 50,
  personas: 2,
  posters: 1,
  tierSloppyPct: 20,
  tierAveragePct: 30,
  tierSkilledPct: 50,
  botOrdersPerMin: 3,
  maxOpenOrders: 2,
  maxPositionPct: 10,
  globalOrdersPerMin: 100,
  llmCallsPerDay: 0,
};

async function census(world: World) {
  const { db } = world;
  await db.query("delete from db_census_snapshot");
  const snapshot = (month: string, takenAt: string) => ({
    month,
    takenAt,
    source: "cron",
    data: {
      version: 1,
      takenAt,
      statsReset: null,
      tables: [{ table: "t", inserts: 1, updates: 2, deletes: 3 }],
      products: [],
    },
  });
  await insert(db, "db_census_snapshot", [
    snapshot("2025-01", "2025-01-02T03:40:00.000Z"),
    snapshot("2026-01", "2026-01-02T03:40:00.000Z"),
  ]);
  await forgetAudit(world);
}

async function logs(world: World) {
  await world.db.query("delete from blog_post where slug like 'case-shelf%'");
  await insert(world.db, "blog_post", [
    {
      id: id(world, "log"),
      slug: `case-shelf-${short(world)}`,
      title: "t",
      date: "2026-01-01",
      description: "d",
      content: "c",
      updatedAt: at(1),
    },
  ]);
  await forgetAudit(world);
}

async function notes(world: World) {
  const { db, ids } = world;
  await db.query("delete from context_note");
  await insert(db, "rmheet", [
    {
      id: id(world, "noted"),
      userId: ids.member,
      content: "noted",
      createdAt: at(1),
      updatedAt: at(1),
    },
  ]);
  await db.query(`update rmheet set "hasNote" = false where id = $1`, [
    id(world, "noted"),
  ]);
  const note = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    postId: id(world, "noted"),
    authorId: ids[name === "shown" ? "other" : "admin"],
    body: "a note of some length",
    createdAt: at(1),
    ...more,
  });
  await insert(db, "context_note", [
    note("shown", { visible: true, hidden: true }),
    note("plain"),
  ]);
  const raters = [ids.member, ids.other, ids.admin];
  await insert(
    db,
    "context_note_rating",
    raters.map((raterId, n) => ({
      id: id(world, `rating${n}`),
      noteId: id(world, "shown"),
      raterId,
      helpful: true,
      createdAt: at(1 + n),
    })),
  );
  // Five other notes, on which the third rater answers otherwise.
  for (let k = 0; k < 5; k++) {
    await insert(db, "rmheet", [
      {
        id: id(world, `post${k}`),
        userId: ids.member,
        content: "p",
        createdAt: at(1),
        updatedAt: at(1),
      },
    ]);
    await insert(db, "context_note", [
      note(`more${k}`, { postId: id(world, `post${k}`) }),
    ]);
    await insert(
      db,
      "context_note_rating",
      raters.map((raterId, n) => ({
        id: id(world, `rating${k}-${n}`),
        noteId: id(world, `more${k}`),
        raterId,
        helpful: n !== 2,
        createdAt: at(1),
      })),
    );
  }
}

const noteRows = (world: World) => [
  {
    text: `select id, "helpfulCount", "notCount", visible, hidden from context_note where "postId" = $1
      order by id`,
    values: [id(world, "noted")],
  },
  {
    text: `select "hasNote" from rmheet where id = $1`,
    values: [id(world, "noted")],
  },
];

async function puzzles(world: World) {
  const { db, ids } = world;
  for (const table of [
    "daily_puzzle",
    "daily_puzzle_score",
    "daily_puzzle_report",
  ])
    await db.query(`delete from ${table}`);
  const data: Record<string, unknown> = {
    alibi: {
      scenario: "s é",
      suspects: [{ name: "A", alibi: "a" }, { name: "B" }],
      _solution: { guiltyName: "A", contradiction: { explanation: "why" } },
    },
    spectrum: {
      label: "l",
      items: [{ name: "x" }, { name: "y" }],
      _solution: [
        { trueRank: 2, name: "x", displayValue: 1.5 },
        { trueRank: 1, name: "y", displayValue: "one" },
      ],
      _funFact: "f",
    },
    outcast: {
      rounds: [
        {
          roundNumber: 1,
          items: [{ name: "i" }, { name: "j" }],
          _solution: { outcastName: "j", trait: "t", redHerring: "r" },
        },
      ],
    },
    chainlink: {
      startWord: "a",
      endWord: "b",
      parLinks: 3,
      _exampleChain: ["a", "c", "b"],
      _connectionExplanations: ["e1", "e2"],
    },
    impostor: {
      topic: "t",
      statements: [{ text: "one" }],
      _solution: [{ isFake: true, text: "one", explanation: "made up" }],
    },
  };
  await insert(
    db,
    "daily_puzzle",
    Object.entries(data).flatMap(([gameMode, value]) =>
      [1, 0, -3].map((n) => ({
        id: id(world, `${gameMode}${n}`),
        gameMode,
        dateKey: puzzleDay(n),
        source: "ai",
        data: value,
        createdAt: at(1),
      })),
    ),
  );
  await insert(db, "daily_puzzle_score", [
    {
      id: id(world, "score"),
      userId: ids.member,
      gameMode: "alibi",
      dateKey: puzzleDay(0),
    },
  ]);
  const report = (
    name: string,
    userId: string,
    hour: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: id(world, name),
    userId,
    gameMode: "alibi",
    dateKey: puzzleDay(0),
    kind: "unclear",
    note: `n ${name}`,
    updatedAt: at(2, hour),
    ...more,
  });
  await insert(db, "daily_puzzle_report", [
    report("r1", ids.member, 1),
    report("r2", ids.other, 2, {
      kind: "other",
      reviewedAt: at(3),
      reviewOutcome: "fault",
      reviewNote: "yes",
    }),
    report("r3", ids.admin, 3, { kind: "nonsense" }),
  ]);
}

async function balances(world: World) {
  await world.db.query("delete from deepseek_balance_snapshot");
  const sample = (
    n: number,
    currency: string,
    createdAt: string,
    total: number,
  ) => ({
    id: id(world, `bal${n}`),
    createdAt,
    hourBucket: createdAt,
    currency,
    isAvailable: true,
    totalBalance: total,
    grantedBalance: 1.5,
    toppedUpBalance: total - 1.5,
    source: n % 2 ? "cron" : "manual",
  });
  await insert(world.db, "deepseek_balance_snapshot", [
    sample(0, "USD", hoursAgo(30), 20.1234),
    sample(1, "USD", hoursAgo(20), 18.1),
    sample(2, "USD", hoursAgo(20, 30), 17.0005),
    sample(3, "USD", hoursAgo(10), 40),
    sample(4, "USD", hoursAgo(2), 33.3),
    sample(5, "CNY", hoursAgo(2, 1), 7),
    sample(6, "USD", at(1), 99),
  ]);
}

async function coins(world: World) {
  const { db, ids } = world;
  await db.query("delete from coin_transaction");
  const move = (
    n: number,
    senderId: string | null,
    recipientId: string | null,
    amount: number,
    type: string,
    createdAt = hoursAgo(2),
  ) => ({
    id: id(world, `coin${n}`),
    senderId,
    recipientId,
    amount,
    type,
    createdAt,
  });
  const types = (
    await db.query(
      `select enumlabel from pg_enum e join pg_type t on t.oid = e.enumtypid
        where t.typname = 'CoinTxnType' order by enumsortorder`,
    )
  ).rows.map((row) => row.enumlabel as string);
  await insert(db, "coin_transaction", [
    move(0, null, ids.member, 500, types[0]!),
    move(1, ids.member, null, 120, types[1]!),
    move(2, ids.member, ids.other, 30, types[2]!),
    move(3, null, ids.other, 77, types[1]!, hoursAgo(24 * 10)),
    move(4, null, ids.member, 1, types[2]!, at(1)),
  ]);
}

const get = (
  endpoint: string,
  paths: Case["paths"],
  more: Partial<Case> = {},
): Case => ({ endpoint, paths, ...more });

export const adminShelf: Domain = {
  name: "adminShelf",
  cases: [
    get("GET /api/admin/albums", ["/api/admin/albums"], { before: albums }),
    {
      endpoint: "POST /api/admin/albums",
      paths: ["/api/admin/albums"],
      before: albums,
      bodies: [
        { title: "  Case title ", description: " d " },
        { title: "Héllo!" },
        { title: "" },
        { title: "x", description: null },
        "{",
      ],
      rows: albumRows,
    },
    {
      endpoint: "PATCH /api/admin/albums/$id",
      paths: (w) => [
        `/api/admin/albums/${id(w, "a")}`,
        "/api/admin/albums/none",
      ],
      before: albums,
      bodies: [
        { title: " New " },
        { description: "" },
        {},
        { title: null },
        "[]",
      ],
      rows: albumRows,
    },
    {
      endpoint: "POST /api/admin/albums/$id/reorder",
      paths: (w) => [`/api/admin/albums/${id(w, "b")}/reorder`],
      before: albums,
      bodies: (w) => [
        {
          ids: [id(w, "slide0"), "nobody", id(w, "slide1"), id(w, "slide2")],
        },
        { ids: [] },
        { ids: [1] },
        {},
      ],
      rows: albumRows,
    },
    {
      endpoint: "POST /api/admin/albums/reorder",
      paths: ["/api/admin/albums/reorder"],
      before: albums,
      bodies: (w) => [
        { ids: [id(w, "c"), id(w, "a"), id(w, "b"), id(w, "a")] },
        { ids: "no" },
        "x",
      ],
      rows: albumRows,
    },
    get(
      "GET /api/admin/api-keys",
      (w) => [
        "/api/admin/api-keys",
        "/api/admin/api-keys?cursor=r:2",
        "/api/admin/api-keys?cursor=r:50",
        "/api/admin/api-keys?cursor=i:",
        `/api/admin/api-keys?cursor=i:key-${short(w)}-20`,
        "/api/admin/api-keys?cursor=x",
        "/api/admin/api-keys?status=active",
        "/api/admin/api-keys?status=suspended",
        "/api/admin/api-keys?status=expired",
        "/api/admin/api-keys?errors=high",
        "/api/admin/api-keys?owner=%40nobody_at_all",
        "/api/admin/api-keys?owner=a%25",
        "/api/admin/api-keys?status=other",
      ],
      { before: keys },
    ),
    get("GET /api/admin/bots", ["/api/admin/bots"], { before: saved }),
    {
      endpoint: "PUT /api/admin/bots",
      paths: ["/api/admin/bots"],
      before: bots,
      bodies: [
        knobs,
        { ...knobs, extra: 1, postRateMultiplier: 0 },
        { ...knobs, createBatch: 0 },
        { ...knobs, maxPostsPerTick: 1.5 },
        {},
      ],
      rows: botRows,
      unstable: ["updatedAt"],
    },
    get("GET /api/admin/bots/traders", ["/api/admin/bots/traders"], {
      before: saved,
    }),
    {
      endpoint: "PUT /api/admin/bots/traders",
      paths: ["/api/admin/bots/traders"],
      before: bots,
      bodies: [
        trading,
        { ...trading, tierSkilledPct: 10 },
        { ...trading, sharePct: 101 },
        { ...trading, enabled: "yes" },
      ],
      rows: botRows,
    },
    get(
      "GET /api/admin/census",
      [
        "/api/admin/census",
        "/api/admin/census?month=2026-01",
        "/api/admin/census?month=2025-01",
        "/api/admin/census?month=2024-01",
        "/api/admin/census?month=2026-13",
      ],
      {
        before: async (world) => {
          await unbot(world);
          await census(world);
        },
        fresh: true,
        // Postgres counts its own reads, so these differ between any two censuses.
        unstable: [
          "liveRows",
          "inserts",
          "updates",
          "deletes",
          "indexScans",
          "bytes",
          "lastAutoanalyze",
          "lastAnalyze",
        ],
      },
    ),
    {
      endpoint: "POST /api/admin/census",
      paths: ["/api/admin/census"],
      before: census,
      bodies: [{}, { a: 1 }, "x"],
      rows: (w) => [
        {
          text: `select source, data->>'version', data->'activeDays',
            jsonb_array_length(data->'products'), jsonb_array_length(data->'tables')
            from db_census_snapshot order by month`,
        },
        audit(w),
      ],
      unstable: ["takenAt", "month"],
    },
    {
      endpoint: "DELETE /api/admin/blog",
      paths: (w) => [
        `/api/admin/blog?slug=case-shelf-${short(w)}`,
        "/api/admin/blog?slug=none",
        "/api/admin/blog",
      ],
      before: logs,
      rows: (w) => [
        { text: "select slug from blog_post where slug like 'case-shelf%'" },
        audit(w),
      ],
    },
    {
      endpoint: "PATCH /api/admin/context-notes/$id",
      paths: (w) => [
        `/api/admin/context-notes/${id(w, "shown")}`,
        `/api/admin/context-notes/${id(w, "plain")}`,
        "/api/admin/context-notes/none",
      ],
      before: notes,
      bodies: [{ hidden: true }, { hidden: false }, { hidden: 1 }],
      rows: noteRows,
    },
    get(
      "GET /api/admin/daily-puzzles",
      [
        ...["alibi", "spectrum", "outcast", "chainlink", "impostor"].map(
          (mode) => `/api/admin/daily-puzzles?mode=${mode}`,
        ),
        "/api/admin/daily-puzzles?mode=other",
        "/api/admin/daily-puzzles",
      ],
      { before: puzzles },
    ),
    get(
      "GET /api/admin/deepseek/history",
      [
        "/api/admin/deepseek/history",
        "/api/admin/deepseek/history?hours=15",
        "/api/admin/deepseek/history?hours=9600",
        "/api/admin/deepseek/history?hours=1",
        "/api/admin/deepseek/history?hours=0",
        "/api/admin/deepseek/history?hours=x",
      ],
      { before: balances },
    ),
    get(
      "GET /api/admin/economy",
      [
        "/api/admin/economy",
        "/api/admin/economy?days=30",
        "/api/admin/economy?days=365.9",
        "/api/admin/economy?days=-2",
        "/api/admin/economy?days=x",
      ],
      { before: coins },
    ),
    get("GET /api/admin/email/ai/design", ["/api/admin/email/ai/design"]),
  ],
};
