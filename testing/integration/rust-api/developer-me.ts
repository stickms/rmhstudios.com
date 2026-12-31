/** A key owner's own things (practice, reading, deletions, decks, games) that the developer API reads. */
import type { Case, World } from "./cases";
import { insert } from "./insert";
import { read } from "./developer-read";

const iso = (day: number, second = 0) =>
  `2026-12-${String(day).padStart(2, "0")}T12:00:${String(second).padStart(2, "0")}.000`;
const cursor = (text: string) => Buffer.from(text).toString("base64url");

export async function seedMine(world: World) {
  const { member, other } = world.ids;
  const at = (name: string) => `${member}-${name}`;
  const db = world.db;
  await insert(
    db,
    "rmhtype_profile",
    ["easy", "hard"].map((difficulty, i) => ({
      id: at(`tp${i}`),
      userId: member,
      difficulty,
      totalGamesPlayed: 3 + i,
      bestWpm: 80.5,
      avgWpm: 1e-7,
      createdAt: iso(1),
      updatedAt: iso(2),
    })),
  );
  await insert(db, "rmhtype_lesson_progress", [
    {
      userId: member,
      lessonId: "b",
      bestWpm: 10,
      bestAccuracy: 99.9,
      stars: 2,
      attempts: 1,
      completedAt: iso(1),
      updatedAt: iso(1),
    },
    {
      userId: member,
      lessonId: "a",
      bestWpm: 0.1,
      bestAccuracy: 1,
      stars: 0,
      attempts: 2,
      updatedAt: iso(1),
    },
  ]);
  await insert(
    db,
    "rmhtype_daily_entry",
    ["20261201", "20261202", "20261230", "20250101"].map((day) => ({
      id: at(`daily${day}`),
      userId: member,
      day,
      passageId: "p",
      startedAt: iso(1),
      finishedAt: day.endsWith("02") ? null : iso(1),
      wpm: day.endsWith("02") ? null : 55.25,
      accuracy: 0.97,
      timeMs: 1000,
    })),
  );
  const key = (
    k: string,
    layout: string,
    attempts: number,
    errors: number,
    totalMs: number,
  ) => ({
    userId: member,
    key: k,
    layout,
    attempts,
    errors,
    totalMs,
    updatedAt: iso(1),
  });
  await insert(db, "rmhtype_key_stat", [
    key("a", "qwerty", 10, 1, 3000),
    key("A", "dvorak", 10, 1, 3000),
    key("é", "qwerty", 10, 1, 3000),
    key("z", "qwerty", 7, 3, 1000),
    key(";", "qwerty", 5, 0, 10),
    key("q", "qwerty", 4, 4, 9000),
  ]);
  await insert(
    db,
    "music_practice_entry",
    [1, 2, 3].map((n) => ({
      id: 9_000_000 + (parseInt(at("").slice(0, 4), 36) % 100_000) * 10 + n,
      userId: member,
      kind: "song",
      refId: `r${n}`,
      mode: n === 2 ? null : "m",
      score: n,
      durationMs: null,
      createdAt: iso(n === 3 ? 2 : n),
    })),
  );
  await insert(db, "rmhstudy_profile", [
    {
      id: at("sp"),
      userId: member,
      weeklyGoalMinutes: 90,
      timeZone: "Europe/Paris",
      updatedAt: iso(1),
      createdAt: iso(1),
    },
  ]);
  await insert(
    db,
    "rmhstudy_session",
    [1, 2, 3].map((n) => ({
      id: at(`s${n}`),
      userId: member,
      profileId: at("sp"),
      focusTimeMs: n * 1000,
      breakTimeMs: 5,
      sessionsInRun: n,
      startedAt: iso(n === 3 ? 2 : n),
      endedAt: n === 1 ? null : iso(n + 1),
    })),
  );
  const mark = (n: number, docKind: string, docKey: string, more = {}) => ({
    id: at(`h${n}`),
    userId: member,
    docKind,
    docKey,
    unit: "u",
    exact: `quote ${n} "é"`,
    prefix: "",
    suffix: "",
    start: 0,
    end: 1,
    version: "1",
    createdAt: iso(n),
    updatedAt: iso(10 - n),
    ...more,
  });
  await insert(db, "library_document", [
    {
      id: at("book"),
      slug: at("book"),
      title: "Book",
      description: "d",
      pages: 10,
      pdfKey: "k",
      sizeBytes: 1,
      createdAt: iso(1),
    },
    {
      id: at("hid"),
      slug: at("hid"),
      title: "Hidden",
      description: "d",
      pages: 10,
      pdfKey: "k",
      sizeBytes: 1,
      hidden: true,
      createdAt: iso(1),
    },
  ]);
  await insert(db, "reading_highlight", [
    mark(1, "library", at("book"), { note: "n", isPublic: true }),
    mark(2, "library", at("hid")),
    mark(3, "blog", "rust-dev-one"),
    mark(4, "news", "rust-dev-one"),
    mark(5, "blog", "gone"),
    mark(6, "library", at("book"), { createdAt: iso(5), updatedAt: iso(5) }),
  ]);
  await insert(
    db,
    "reading_shelf_entry",
    (["want", "reading", "read", "read"] as const).map((shelf, i) => ({
      id: at(`shelf${i}`),
      userId: member,
      docSlug: at(`slug${i}`),
      title: `T${i}`,
      shelf,
      pages: 100 + i,
      finishedAt: shelf === "read" ? iso(i) : null,
      createdAt: iso(1),
      updatedAt: iso(i + 1),
    })),
  );
  await insert(db, "reading_goal", [
    {
      id: at("goal"),
      userId: member,
      year: 2026,
      unit: "pages",
      target: 500,
      createdAt: iso(1),
      updatedAt: iso(1),
    },
    {
      id: at("goal2"),
      userId: other,
      year: 2026,
      unit: "books",
      target: 5,
      createdAt: iso(1),
      updatedAt: iso(1),
    },
  ]);
  await world.db.query(
    `insert into sync_tombstone ("userId", kind, "entityId", "deletedAt")
     select $1, k, k || n, now() - n * interval '30 days' - interval '1 hour' * n
     from unnest(array['highlight','deck','card','bookmark','shelf_entry']) k, generate_series(0, 3) n`,
    [member],
  );
  await insert(
    db,
    "flashcard_deck",
    [1, 2, 3].map((n) => ({
      id: at(`deck${n}`),
      userId: n === 3 ? other : member,
      title: `Deck ${n}`,
      description: n === 1 ? "d" : null,
      isPublic: n === 1,
      cardCount: 4,
      createdAt: iso(1),
      updatedAt: iso(n === 2 ? 1 : n),
    })),
  );
  const card = (n: number, deck: number, more = {}) => ({
    id: at(`card${n}`),
    deckId: at(`deck${deck}`),
    front: `f${n}`,
    back: "b",
    position: n,
    createdAt: iso(n),
    ...more,
  });
  await insert(db, "flashcard", [
    card(1, 1, {
      externalId: "x",
      frontImageUrl: "/i.png",
      frontImageAlt: null,
    }),
    card(2, 1, { kind: "cloze" }),
    card(3, 1, { sourceId: at("card2"), kind: "cloze", position: 2 }),
    card(4, 1, {
      kind: "occlusion",
      frontImageUrl: "/o.png",
      frontImageAlt: "o",
      occlusion: {
        mode: "hide-one",
        masks: [
          { x: 0.123456, y: 0, w: 0.5, h: 0.5, label: " l " },
          { id: 7, x: 0, y: 0, w: 1, h: 1, label: "m" },
        ],
      },
    }),
    card(5, 1, {
      kind: "occlusion",
      occlusion: { mode: "no" },
      frontSoundUrl: "/s",
      frontSoundText: "t",
      frontSoundMs: 5,
    }),
    card(6, 1, {
      position: 1,
      backSoundUrl: "/b",
      backImageUrl: "/bb",
      backImageAlt: "a",
    }),
    card(7, 3),
  ]);
  const seen = (n: number, more: Record<string, unknown>) => ({
    id: at(`rev${n}`),
    userId: member,
    cardId: at(`card${n}`),
    easeFactor: 2.5,
    intervalDays: 1,
    repetitions: 1,
    updatedAt: iso(1),
    ...more,
  });
  await insert(db, "flashcard_review", [
    seen(1, { dueAt: "2020-01-01T00:00:00" }),
    seen(5, { dueAt: "2020-01-01T00:00:00", suspendedAt: iso(1) }),
    seen(6, { dueAt: new Date(Date.now() + 3_600_000).toISOString() }),
  ]);
  for (const [i, userId] of [member, other].entries()) {
    await insert(db, "game_playtime", [
      {
        userId,
        gameId: "vega",
        totalSeconds: 7265,
        lastPlayedAt: iso(5),
        lastHeartbeatAt: iso(5),
      },
      {
        userId,
        gameId: "balatro",
        totalSeconds: 59,
        lastPlayedAt: iso(6 + i),
        lastHeartbeatAt: iso(6),
      },
    ]);
    const day = (ago: number) =>
      new Date(Date.now() - ago * 86_400_000).toISOString().slice(0, 10);
    await insert(
      db,
      "game_playtime_day",
      [0, 6, 7, 29, 30].map((ago) => ({
        userId,
        gameId: "vega",
        day: day(ago),
        seconds: 125 + ago,
      })),
    );
  }
  await db.query(
    `update "user" set "playtimePrivacy" = 'followers' where id = $1`,
    [other],
  );
  await insert(db, "game_personal_best", [
    ...["vega", "vega", "balatro", "gone-game"].map((gameId, i) => ({
      id: 8_000_000 + (parseInt(at("").slice(0, 4), 36) % 100_000) * 10 + i,
      userId: member,
      gameId,
      score: 10 + i,
      previous: i ? i : null,
      createdAt: iso(i === 1 ? 1 : i + 1),
    })),
  ]);
}

export const achieve = async (world: World, ids: string[]) =>
  insert(
    world.db,
    "user_achievement",
    ids.map((achievementId, i) => ({
      id: `${world.ids.member}-ach${i}`,
      userId: world.ids.member,
      achievementId,
      progress: 1,
      unlockedAt: i === 2 ? null : iso(i < 2 ? 1 : i),
      createdAt: iso(1),
      updatedAt: iso(1),
    })),
  );

export function mineCases(): Case[] {
  const deck = (end: string, ...queries: string[]): Case => ({
    ...read(`/api/v1/me/decks/$id${end}`),
    paths: ({ ids }) => [
      ...["deck1", "deck2", "deck3", "none", "x".repeat(70)].map(
        (name) => `/api/v1/me/decks/${ids.member}-${name}${end}`,
      ),
      ...queries.map((q) => `/api/v1/me/decks/${ids.member}-deck1${end}?${q}`),
    ],
  });
  const q = (path: string, ...queries: string[]) =>
    read(path, ...queries.map((query) => `${path}?${query}`));
  return [
    q("/api/v1/me/typing"),
    q(
      "/api/v1/me/typing/daily",
      "from=2026-12-01&to=20261202",
      "to=2026-12-30",
      "from=2025-01-01",
      "from=&to=",
      "from=2026-02-30",
      "to=x",
      "from=2026-12-31&to=2026-12-01",
      "from=12345678901",
    ),
    q(
      "/api/v1/me/typing/keys",
      "layout=qwerty",
      "layout=dvorak",
      "layout=",
      "layout=x",
    ),
    q(
      "/api/v1/me/music/practice",
      "limit=1",
      "limit=2&since=2026-12-02T00:00:00Z",
      "limit=0",
      "limit=abc",
      "limit=1.5",
      "limit=101",
      "since=x",
      `cursor=${encodeURIComponent("2026-12-02T12:00:00.000Z|99999999999")}`,
      "cursor=x",
      `cursor=${"x".repeat(121)}`,
    ),
    q(
      "/api/v1/me/focus-sessions",
      "limit=1",
      "since=2026-12-02T12:00:00%2B00:00",
      `limit=1&cursor=${encodeURIComponent("2026-12-02T12:00:00.000Z|zzz")}`,
      "cursor=a|b|c",
    ),
    q(
      "/api/v1/me/highlights",
      "limit=2",
      "kind=blog",
      "kind=x",
      "hasNote=true",
      "hasNote=false",
      "visibility=public",
      "visibility=private",
      "since=2026-12-05T00:00:00Z",
      "since=x",
      `cursor=${cursor("c|2026-12-05T12:00:00.000Z|zzz")}`,
      `cursor=${cursor("u|2026-12-05T12:00:00.000Z|a")}`,
      "cursor=!!!",
      "limit=999",
    ),
    q("/api/v1/me/shelves", "shelf=read", "shelf=want", "shelf=x", "shelf="),
    q(
      "/api/v1/me/reading-goal",
      "year=2026",
      "year=2025",
      "year=1999",
      "year=2201",
      "year=x",
      "year=",
    ),
    q(
      "/api/v1/me/deleted",
      ...["highlight", "deck", "card", "bookmark", "shelf_entry"].map(
        (k) => `kind=${k}`,
      ),
      "kind=deck&limit=1",
      "kind=x",
      "kind=deck&since=2020-01-01T00:00:00Z",
      "kind=deck&since=2026-11-20T00:00:00Z",
      "kind=deck&since=x",
      `kind=deck&cursor=${cursor("2026-12-01T00:00:00.000Z|1")}`,
      "kind=deck&cursor=x",
      "kind=deck&limit=0",
    ),
    q(
      "/api/v1/me/decks",
      "limit=1",
      "limit=0",
      "limit=",
      "cursor=",
      "cursor=x",
      `cursor=${cursor("2026-12-03T12:00:00.000Z|zzz")}`,
    ),
    deck(""),
    { ...deck("/due"), unstable: ["request_id", "asOf"] },
    deck(
      "/cards",
      "limit=2",
      "since=2026-12-03T00:00:00Z",
      "since=x",
      "cursor=x",
      `cursor=${cursor("2|a")}`,
      "limit=101",
    ),
    // Titles that another domain's rows left at one moment come in whatever order Node's query finds them.
    { ...q("/api/v1/me/games"), anyOrder: ["data"] },
    {
      ...read("/api/v1/me/games/$gameId/days"),
      paths: [
        "",
        "?from=2026-12-01&to=2026-12-31",
        "?from=2026-12-31&to=2026-12-01",
        "?from=2026-01-01",
        "?from=2026-02-30",
        "?to=",
      ]
        .map((query) => `/api/v1/me/games/vega/days${query}`)
        .concat("/api/v1/me/games/nothing/days"),
    },
    {
      ...read("/api/v1/users/$handle/games"),
      anyOrder: ["data"],
      // `member` follows `other`, who shows playtime to followers alone.
      paths: ({ ids }) => [
        ...[ids.member, ids.other, ids.admin].map(
          (id) => `/api/v1/users/h_${id.toLowerCase()}/games`,
        ),
        `/api/v1/users/@H_${ids.other}/games`,
        "/api/v1/users/nobody/games",
      ],
    },
    q(
      "/api/v1/me/achievements",
      "limit=1",
      "gameId=vega",
      "gameId=X!",
      "gameId=nothing",
      "cursor=x",
      `cursor=${cursor(`${Date.parse("2026-12-05T12:00:00Z")}:zzz`)}`,
    ),
    q(
      "/api/v1/me/personal-bests",
      "limit=1",
      "gameId=vega",
      "gameId=nothing",
      "gameId=",
      "since=2026-12-02T00:00:00.000Z",
      "since=x",
      `cursor=${cursor("balatro")}`,
      "cursor=!!",
    ),
  ];
}
