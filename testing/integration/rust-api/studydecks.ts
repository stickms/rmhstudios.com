import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const at = (world: World, name: string) => `${world.ids.member}-s-${name}`;
const OLD = "2026-01-02T03:04:05.678Z";
const LATER = "2026-03-04T05:06:07.000Z";
/** Far enough that a source never counts as changed since. */
const SOON = "2099-01-01T00:00:00.000Z";
const everyone = ({ ids }: World) => [
  ids.member,
  ids.other,
  ids.admin,
  ids.banned,
];

/**
 * `member` owns a paced deck, a public one and two copies. `admin` owns decks that `member` edits, is invited to, has
 * copied and may no longer see. `other` edits one of the member's and owns a copy whose source has changed.
 */
async function reset(world: World) {
  const { db, ids } = world;
  const all = everyone(world);
  for (const table of [
    "flashcard_review_log",
    "flashcard_review",
    "flashcard_reminder",
    "deck_rating",
  ])
    await db.query(`delete from ${table} where "userId" = any($1)`, [all]);
  await db.query(
    'delete from flashcard_deck where "userId" = any($1) and (id like $2 or "clonedFromId" like $2)',
    [all, `${ids.member}-%`],
  );
  await db.query('delete from deck_folder where id = $1', [at(world, "f")]);
  await insert(db, "deck_folder", [
    {
      id: at(world, "f"),
      userId: ids.member,
      name: "Folder",
      position: 5,
      createdAt: OLD,
    },
  ]);
  let order = 0;
  const deck = (
    name: string,
    userId: string,
    more: Record<string, unknown> = {},
  ) => {
    order += 1;
    const moment = `2026-01-0${1 + (order % 9)}T00:00:0${order % 10}.000Z`;
    return {
      id: at(world, name),
      userId,
      title: name,
      createdAt: moment,
      updatedAt: moment,
      ...more,
    };
  };
  await insert(db, "flashcard_deck", [
    deck("own", ids.member, {
      newPerDay: 1,
      testDate: "2099-01-31",
      extraNewDay: "2000-01-01",
      extraNew: 10,
      folderId: at(world, "f"),
      cardCount: 4,
    }),
    deck("plain", ids.member, {
      isPublic: true,
      acceptsSuggestions: true,
      frontLang: "fr-FR",
      backLang: "tlh",
      description: 'Quotes " and 100% _ \\ emoji 🎴',
      cardCount: 3,
    }),
    deck("shared", ids.admin, { cardCount: 2 }),
    deck("invite", ids.admin),
    deck("pub", ids.admin, {
      isPublic: true,
      acceptsSuggestions: true,
      ratingSum: 14,
      ratingCount: 3,
      copyCount: 2,
      cardCount: 4,
      cardsChangedAt: LATER,
    }),
    deck("removed", ids.admin, {
      isPublic: true,
      moderatedAt: OLD,
      cardCount: 1,
    }),
    deck("copy", ids.member, {
      clonedFromId: at(world, "pub"),
      sourceSyncedAt: SOON,
      cardCount: 1,
    }),
    deck("orphan", ids.member, {
      clonedFromId: at(world, "gone"),
      cardCount: 0,
    }),
    deck("stale", ids.other, {
      clonedFromId: at(world, "pub"),
      sourceSyncedAt: OLD,
    }),
  ]);
  await insert(db, "deck_editor", [
    {
      deckId: at(world, "shared"),
      userId: ids.member,
      invitedById: ids.admin,
      status: "accepted",
      createdAt: OLD,
      acceptedAt: OLD,
    },
    {
      deckId: at(world, "plain"),
      userId: ids.other,
      invitedById: ids.member,
      status: "accepted",
      createdAt: OLD,
      acceptedAt: LATER,
    },
    {
      deckId: at(world, "plain"),
      userId: ids.banned,
      invitedById: ids.member,
      status: "accepted",
      createdAt: OLD,
      acceptedAt: LATER,
    },
  ]);
  // An open invitation is a recent one.
  await db.query(
    `insert into deck_editor ("deckId", "userId", "invitedById", status, "createdAt")
      values ($1, $2, $3, 'pending', date_trunc('day', now()) - interval '1 day')`,
    [at(world, "invite"), ids.member, ids.admin],
  );
  const card = (
    name: string,
    deckName: string,
    position: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    deckId: at(world, deckName),
    front: name,
    back: `back of ${name}`,
    kind: "basic",
    position,
    createdAt: OLD,
    ...more,
  });
  const picture = {
    frontImageUrl: "/api/feed/image/a.webp",
    frontImageAlt: "A front",
    backImageUrl: "/api/feed/image/b.webp",
    backImageAlt: " spaced ",
  };
  const sound = {
    frontSoundUrl: "/api/study/card-sound/a.webm",
    frontSoundText: "said",
    frontSoundMs: 900,
    backSoundUrl: "/api/study/card-sound/b.webm",
    backSoundText: "answered",
    backSoundMs: 800,
  };
  const occlusion = {
    mode: "hide-all",
    masks: [
      { id: 2, x: 0.1, y: 0.2, w: 0.3, h: 0.123456, label: " heart " },
      { x: 0.5, y: 0.5, w: 0.2, h: 0.2, label: "lung" },
    ],
  };
  const family = (deckName: string, prefix: string) => [
    card(`${prefix}rev`, deckName, 1, {
      kind: "reversible",
      ...picture,
      ...sound,
    }),
    card(`${prefix}rev-r`, deckName, 1, {
      kind: "reversible",
      sourceId: at(world, `${prefix}rev`),
      front: `back of ${prefix}rev`,
      back: `${prefix}rev`,
    }),
    card(`${prefix}note`, deckName, 2, {
      kind: "cloze",
      front: "{{c1::a::hint}} and {{c2::b}}",
      back: "",
      backImageUrl: "/api/feed/image/c.webp",
      backImageAlt: "C",
    }),
    card(`${prefix}c1`, deckName, 2, {
      kind: "cloze",
      sourceId: at(world, `${prefix}note`),
      clozeIndex: 1,
    }),
    card(`${prefix}c2`, deckName, 2, {
      kind: "cloze",
      sourceId: at(world, `${prefix}note`),
      clozeIndex: 2,
    }),
    card(`${prefix}map`, deckName, 3, {
      kind: "occlusion",
      occlusion,
      frontImageUrl: "/api/feed/image/m.webp",
      frontImageAlt: "Map",
      back: " a note ",
    }),
    card(`${prefix}m2`, deckName, 3, {
      kind: "occlusion",
      sourceId: at(world, `${prefix}map`),
      clozeIndex: 2,
    }),
    card(`${prefix}m9`, deckName, 3, {
      kind: "occlusion",
      sourceId: at(world, `${prefix}map`),
      clozeIndex: 9,
    }),
  ];
  await insert(db, "flashcard", [
    ...family("own", "o-"),
    card("o-last", "own", 4),
    card("p1", "plain", 0),
    card("p2", "plain", 1, sound),
    card("p3", "plain", 2),
    card("s1", "shared", 0, sound),
    card("s2", "shared", 1),
    card("i1", "invite", 0),
    ...family("pub", "u-"),
    card("u-first", "pub", 0),
    card("x1", "removed", 0),
    card("k1", "copy", 0, { originCardId: at(world, "u-first").slice(0, 30) }),
  ]);
  const review = (
    cardName: string,
    userId: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: `${at(world, cardName)}-${userId.slice(-6)}`,
    userId,
    cardId: at(world, cardName),
    easeFactor: 2.36,
    intervalDays: 6,
    repetitions: 2,
    dueAt: OLD,
    updatedAt: OLD,
    ...more,
  });
  await insert(db, "flashcard_review", [
    review("o-rev", ids.member),
    review("o-c1", ids.member),
    review("o-c2", ids.member, {
      suspendedAt: OLD,
      suspendReason: "leech",
      lapses: 8,
    }),
    review("o-m2", ids.member, { dueAt: SOON, intervalDays: 30 }),
    review("p1", ids.member, { dueAt: LATER, intervalDays: 0 }),
    review("p2", ids.member, {
      suspendedAt: OLD,
      suspendReason: "manual",
    }),
    review("s1", ids.member),
    review("u-first", ids.member, { dueAt: LATER, intervalDays: 40 }),
    review("p1", ids.other),
  ]);
  const log = (
    cardName: string,
    deckName: string,
    days: number,
    grade: number,
    intervalDays: number,
  ) =>
    db.query(
      `insert into flashcard_review_log ("userId", "cardId", "deckId", grade, "intervalDays", "easeFactor", "reviewedAt")
        values ($1, $2, $3, $4, $5, 2.5, date_trunc('day', now()) - make_interval(days => $6) + interval '1 hour')`,
      [
        ids.member,
        at(world, cardName),
        at(world, deckName),
        grade,
        intervalDays,
        days,
      ],
    );
  for (let day = 0; day < 24; day += 1) {
    await log("o-rev", "own", day, day % 4, day % 3 === 0 ? 30 : 5);
  }
  await log("o-c1", "own", 40, 3, 6);
  await log("p1", "plain", 400, 2, 1);
  await log("k1", "copy", 2, 2, 1);
  await insert(db, "deck_rating", [
    {
      deckId: at(world, "pub"),
      userId: ids.other,
      stars: 4,
      createdAt: OLD,
      updatedAt: OLD,
    },
  ]);
  const suggestion = (
    name: string,
    cardName: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    deckId: at(world, "plain"),
    cardId: at(world, cardName),
    suggesterId: ids.other,
    front: "better",
    back: "answer",
    note: 'why "so"',
    baseHash: "0".repeat(64),
    status: "open",
    createdAt: OLD,
    ...more,
  });
  await insert(db, "deck_suggestion", [
    suggestion("g1", "p1"),
    // The hash of `["basic","p3","back of p3"]`: the card is as it was.
    suggestion("g2", "p3", {
      createdAt: LATER,
      baseHash:
        "4259fff788c1f708b750e7d837ea209cfb44451c0fc855831ee05f4f0f53eb0b",
    }),
    suggestion("g3", "p2", {
      suggesterId: ids.member,
      status: "declined",
      declineReason: "no",
    }),
    suggestion("g4", "p2", { suggesterId: ids.member }),
  ]);
  await insert(db, "flashcard_reminder", [
    {
      userId: ids.member,
      enabled: true,
      localTime: "02:30",
      timeZone: "Europe/Paris",
      nextAt: SOON,
      sentSinceReview: 5,
      paused: true,
      updatedAt: OLD,
    },
  ]);
}

/** Twenty reviews of the member's copy, which a rating needs. */
async function studied(world: World) {
  await reset(world);
  await world.db.query(
    `insert into flashcard_review_log ("userId", "cardId", "deckId", grade, "intervalDays", "easeFactor")
      select $1, $2, $3, 2, 1, 2.5 from generate_series(1, 20)`,
    [world.ids.member, at(world, "k1"), at(world, "copy")],
  );
}

/** More than a session holds, with a run of one moment where it would be cut. */
async function crowd(world: World) {
  await reset(world);
  const { db, ids } = world;
  await db.query(
    `insert into flashcard (id, "deckId", front, back, position, "createdAt")
      select $1 || lpad(n::text, 3, '0'), $2, 'f' || n, 'b', n, '2026-01-01' from generate_series(1, 230) n`,
    [at(world, "n"), at(world, "plain")],
  );
  await db.query(
    `insert into flashcard_review (id, "userId", "cardId", "dueAt", "updatedAt")
      select $1 || lpad(n::text, 3, '0'), $3, $2 || lpad(n::text, 3, '0'),
        timestamp '2026-02-01' + make_interval(secs => case when n between 195 and 215 then 195 else n end), '2026-01-01'
      from generate_series(1, 230) n`,
    [at(world, "v"), at(world, "n"), ids.member],
  );
}

const rows =
  (...queries: string[]) =>
  (world: World) =>
    queries.map((text) => ({ text, values: [everyone(world)] }));

const DECKS = rows(
  `select "userId", title, description, "isPublic", "cardCount", "clonedFromId", "sourceSyncedAt" is null as unsynced,
    "notifyUpdates", "acceptsSuggestions", "frontLang", "backLang", "newPerDay", "testDate", "extraNewDay", "extraNew",
    "ratingSum", "ratingCount", "copyCount", "updatedAt" > now() - interval '1 minute' as touched
    from flashcard_deck where "userId" = any($1) order by "userId", title, "clonedFromId"`,
);
const CARDS = rows(
  `select d."userId", d.title, c.front, c.back, c.kind, c.position, c."clozeIndex", c."sourceId" is null as authored,
    c."originCardId", c."originHash", c.occlusion, c."frontImageUrl", c."frontImageAlt", c."backImageUrl",
    c."backImageAlt", c."frontSoundUrl" from flashcard c join flashcard_deck d on d.id = c."deckId"
    where d."userId" = any($1) order by d."userId", d.title, c.position, c.kind, c."clozeIndex", c.front`,
);
const RATINGS = rows(
  'select "deckId", "userId", stars from deck_rating where "userId" = any($1) order by "deckId", "userId"',
);
const REMINDERS = rows(
  `select "userId", enabled, "localTime", "timeZone", "nextAt", "sentSinceReview", paused
    from flashcard_reminder where "userId" = any($1) order by "userId"`,
);
const EDITORS = rows(
  'select "deckId", "userId", status from deck_editor where "userId" = any($1) order by "deckId", "userId"',
);

const ALL = [
  "own",
  "plain",
  "shared",
  "invite",
  "pub",
  "removed",
  "copy",
  "orphan",
];
const each =
  (tail: string, names = ALL) =>
  (world: World) => [
    ...names.map((name) => `/api/study/decks/${at(world, name)}${tail}`),
    `/api/study/decks/nothing${tail}`,
  ];
const read = (
  endpoint: string,
  paths: Case["paths"],
  more: Partial<Case> = {},
): Case => ({ endpoint, paths, before: reset, ...more });
const write = (
  endpoint: string,
  paths: Case["paths"],
  bodies: Case["bodies"],
  what: Case["rows"],
  before = reset,
): Case => ({
  endpoint,
  paths,
  ...(bodies ? { bodies } : {}),
  before,
  rows: what,
});
const query = (path: string, queries: string[]) => [
  path,
  ...queries.map((q) => `${path}?${q}`),
];

export const studyDecks: Domain = {
  name: "studydecks",
  cases: [
    read("GET /api/study/review", (world) => [
      ...query("/api/study/review", [
        "tz=UTC",
        "tz=Europe/Paris",
        "tz=Pacific/Kiritimati",
        "after=",
        "after=a%20b",
        "after=1",
        "after=ZZ",
        "folder=",
        "folder=a%20b",
        "folder=nothing",
        `folder=${at(world, "f")}`,
      ]),
    ]),
    read("GET /api/study/review", ["/api/study/review"], {
      before: crowd,
      readers: ["member"],
    }),
    read("GET /api/study/decks/$id/review", each("/review")),
    read(
      "GET /api/study/decks",
      query("/api/study/decks", ["tz=Europe/Paris", "tz=", "tz=America/Lima"]),
    ),
    read("GET /api/study/decks/$id", each(""), {
      nodes: (world) => [`/api/study/decks/${at(world, "stale")}`],
    }),
    write(
      "PATCH /api/study/decks/$id",
      each("", ["own", "plain", "shared", "removed"]),
      [
        { title: "  New  " },
        { description: "  " },
        { isPublic: true },
        { isPublic: false, notifyUpdates: false, acceptsSuggestions: true },
        { frontLang: "de-DE", backLang: null },
        { frontLang: "tlh" },
        { title: " " },
        {},
      ],
      DECKS,
    ),
    write(
      "PUT /api/study/decks/$id/order",
      each("/order", ["plain", "shared"]),
      (world) => [
        { cardIds: ["p3", "p1", "p2"].map((name) => at(world, name)) },
        { cardIds: ["s2", "s1"].map((name) => at(world, name)) },
        { cardIds: [at(world, "p1"), at(world, "p1"), at(world, "p2")] },
        { cardIds: [] },
        { cardIds: [""] },
        {},
      ],
      CARDS,
    ),
    read(
      "GET /api/study/marketplace",
      query("/api/study/marketplace", [
        "sort=rated",
        "sort=copied",
        "sort=cards",
        "sort=none",
        "q=PLA",
        "q=100%25%20_%20%5C",
        "q=%25",
        "q=%20",
        "q=pub&sort=rated",
        `q=${"x".repeat(101)}`,
      ]),
    ),
    {
      ...write(
        "POST /api/study/decks/$id/clone",
        each("/clone", ["pub", "plain", "shared", "removed", "own"]),
        undefined,
        (world) => [...DECKS(world), ...CARDS(world)],
      ),
      unstable: ["id"],
    },
    read("GET /api/study/decks/$id/pace", (world) => [
      ...each("/pace", ["own", "plain", "shared"])(world),
      ...each("/pace?tz=Australia/Adelaide", ["own", "plain"])(world),
    ]),
    write(
      "PATCH /api/study/decks/$id/pace",
      each("/pace", ["own", "plain", "shared"]),
      [
        { newPerDay: 5 },
        { newPerDay: null, testDate: null },
        { newPerDay: 201 },
        { testDate: "2099-02-28" },
        { testDate: "2099-02-30" },
        { testDate: "2001-01-01" },
        { learnMore: true },
        { learnMore: true, tz: "Asia/Tokyo" },
        { learnMore: true, newPerDay: 1 },
        { learnMore: false },
        {},
      ],
      DECKS,
    ),
    read("GET /api/study/stats", (world) => query("/api/study/stats", [
      "tz=Europe/Paris",
      "tz=Pacific/Kiritimati",
      "tz=America/Los_Angeles",
      `deckId=${at(world, "own")}`,
      "deckId=nothing",
      "deckId=",
    ]), { nodes: () => ["/api/study/stats?tz=Nowhere/Town"] }),
    read("GET /api/study/reminders", ["/api/study/reminders"]),
    write(
      "PUT /api/study/reminders",
      ["/api/study/reminders"],
      [
        { enabled: true, time: "18:00", timeZone: "Europe/Paris" },
        { enabled: true, time: "02:30", timeZone: "America/New_York", resume: true },
        { enabled: false, time: "00:00", timeZone: "utc" },
        { enabled: true, time: "23:45", timeZone: "+05:30", resume: true },
        { enabled: true, time: "18:10", timeZone: "UTC" },
        { enabled: true, time: "24:00", timeZone: "UTC" },
        { enabled: true, time: "18:00", timeZone: "Nowhere/Town" },
        { enabled: 1, time: "18:00", timeZone: "UTC" },
        {},
      ],
      REMINDERS,
    ),
    read("GET /api/study/decks/$id/rating", each("/rating")),
    read("GET /api/study/decks/$id/rating", each("/rating", ["pub"]), {
      before: studied,
    }),
    write(
      "PUT /api/study/decks/$id/rating",
      each("/rating", ["pub", "plain", "removed", "shared"]),
      [{ stars: 5 }, { stars: 1 }, { stars: 0 }, { stars: 2.5 }, {}],
      (world) => [...RATINGS(world), ...DECKS(world)],
      studied,
    ),
    write(
      "PUT /api/study/decks/$id/rating",
      each("/rating", ["pub"]),
      [{ stars: 5 }],
      RATINGS,
    ),
    write(
      "DELETE /api/study/decks/$id/rating",
      each("/rating", ["pub", "plain"]),
      undefined,
      (world) => [...RATINGS(world), ...DECKS(world)],
    ),
    read("GET /api/study/decks/$id/editors", each("/editors")),
    write(
      "DELETE /api/study/decks/$id/editors/$userId",
      (world) => [
        `/api/study/decks/${at(world, "plain")}/editors/${world.ids.other}`,
        `/api/study/decks/${at(world, "invite")}/editors/${world.ids.member}`,
        `/api/study/decks/${at(world, "plain")}/editors/nothing`,
      ],
      undefined,
      EDITORS,
    ),
    write(
      "POST /api/study/decks/$id/leave",
      each("/leave", ["plain", "shared", "invite"]),
      undefined,
      EDITORS,
    ),
    read("GET /api/study/decks/$id/suggestions", (world) => [
      ...each("/suggestions", ["plain", "pub"])(world),
      ...each("/suggestions?scope=author", ["plain", "pub"])(world),
      ...each("/suggestions?scope=all", ["plain"])(world),
    ]),
    write(
      "DELETE /api/study/suggestions/$id",
      (world) =>
        ["g1", "g3", "g4", "nothing"].map(
          (name) => `/api/study/suggestions/${at(world, name)}`,
        ),
      undefined,
      rows(
        'select id, status, "decidedAt" is null as open from deck_suggestion where "suggesterId" = any($1) order by id',
      ),
    ),
  ],
};
