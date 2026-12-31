import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;
const OLD = "2026-01-02T03:04:05.678Z";

/** `member` owns `deck` and `private`; `other` edits `private`; `admin` owns a public and a closed one. */
async function reset(world: World) {
  const { db, ids } = world;
  const all = [ids.member, ids.other, ids.admin, ids.banned];
  await db.query('delete from flashcard_review_log where "userId" = any($1)', [
    all,
  ]);
  await db.query('delete from flashcard_review where "userId" = any($1)', [
    all,
  ]);
  await db.query('delete from flashcard_test_result where "userId" = any($1)', [
    all,
  ]);
  await db.query(
    'delete from flashcard_deck where "userId" = any($1) and id like $2',
    [all, `${ids.member}-%`],
  );
  await db.query('delete from deck_folder where "userId" = any($1)', [all]);
  await insert(
    db,
    "deck_folder",
    ["Alpha", "Beta", "Gamma"].map((name, position) => ({
      id: at(world, `f${position}`),
      userId: ids.member,
      name,
      position,
      createdAt: OLD,
    })),
  );
  const deck = (name: string, userId: string, isPublic: boolean) => ({
    id: at(world, name),
    userId,
    title: name,
    isPublic,
    createdAt: OLD,
    updatedAt: OLD,
  });
  await insert(db, "flashcard_deck", [
    deck("private", ids.member, false),
    deck("public", ids.admin, true),
    deck("closed", ids.admin, false),
  ]);
  await insert(db, "deck_editor", [
    {
      deckId: at(world, "private"),
      userId: ids.other,
      invitedById: ids.member,
      status: "accepted",
      createdAt: OLD,
    },
    {
      deckId: at(world, "closed"),
      userId: ids.member,
      invitedById: ids.admin,
      status: "pending",
      createdAt: OLD,
    },
  ]);
  const card = (
    name: string,
    deckName: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    deckId: at(world, deckName),
    front: name,
    back: "b",
    kind: "basic",
    position: 1,
    createdAt: OLD,
    ...more,
  });
  await insert(db, "flashcard", [
    card("c1", "private"),
    card("c2", "private"),
    card("note", "private", { kind: "cloze" }),
    card("gen", "private", {
      kind: "cloze",
      sourceId: at(world, "note"),
      clozeIndex: 1,
    }),
    card("shut", "closed"),
    card("open", "public"),
  ]);
  const review = (
    name: string,
    cardName: string,
    more: Record<string, unknown>,
  ) => ({
    id: at(world, name),
    userId: ids.member,
    cardId: at(world, cardName),
    easeFactor: 2.36,
    intervalDays: 6,
    repetitions: 2,
    dueAt: OLD,
    updatedAt: OLD,
    ...more,
  });
  await insert(db, "flashcard_review", [
    review("v1", "c1", { resetAt: OLD }),
    review("v2", "gen", {
      suspendedAt: OLD,
      suspendReason: "leech",
      lapses: 8,
    }),
  ]);
  await insert(
    db,
    "flashcard_review_log",
    [1, 2, 3].map((n) => ({
      userId: ids.member,
      cardId: at(world, "c1"),
      deckId: at(world, "private"),
      grade: n,
      intervalDays: n,
      easeFactor: 2.5,
      reviewedAt: `2026-02-0${n}T00:00:00.000Z`,
    })),
  );
  await insert(db, "flashcard_test_result", [
    {
      id: Number.parseInt(ids.member.slice(-6), 36) % 1_000_000_000,
      userId: ids.member,
      deckId: at(world, "private"),
      total: 3,
      correct: 2,
      kinds: ["written", "gone"],
      durationMs: 1000,
      missedCardIds: [at(world, "c1")],
      seed: 5,
      createdAt: OLD,
    },
  ]);
}

const rows =
  (...queries: string[]) =>
  ({ ids }: World) =>
    queries.map((text) => ({
      text,
      values: [[ids.member, ids.other, ids.admin, ids.banned]],
    }));

const FOLDERS = rows(
  'select "userId", name, position, collapsed from deck_folder where "userId" = any($1) order by "userId", position, name',
  'select id, "folderId" from flashcard_deck where "userId" = any($1) order by id',
);
const REVIEWS = rows(
  'select "userId", "cardId", "easeFactor", "intervalDays", repetitions, lapses, "suspendedAt" is null as active, "suspendReason", "resetAt" is null as never from flashcard_review where "userId" = any($1) order by "userId", "cardId"',
);
const TESTS = rows(
  'select "userId", "deckId", total, correct, kinds, "durationMs", "missedCardIds", seed from flashcard_test_result where "userId" = any($1) order by "userId", "deckId", seed',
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

const each =
  (base: string, tail: string, names: string[]) => (world: World) => [
    ...names.map((name) => `${base}/${at(world, name)}${tail}`),
    `${base}/nothing${tail}`,
  ];
const folder = (world: World) =>
  each("/api/study/folders", "", ["f0", "f1", "f2"])(world);
const CARDS = ["c1", "c2", "note", "gen", "shut", "open"];
const DECKS = ["private", "public", "closed"];

export const flashcards: Domain = {
  name: "flashcards",
  cases: [
    {
      endpoint: "GET /api/study/folders",
      paths: ["/api/study/folders"],
      before: reset,
    },
    write(
      "POST /api/study/folders",
      ["/api/study/folders"],
      [
        { name: "  New \t\n one " },
        { name: "alpha" },
        { name: "ALPHA " },
        { name: " " },
        { name: "x".repeat(41) },
        {},
      ],
      FOLDERS,
    ),
    write(
      "PATCH /api/study/folders/$id",
      folder,
      [
        { name: "Delta" },
        { name: "beta" },
        { collapsed: true },
        { move: "up" },
        { move: "down" },
        { move: "left" },
        { name: "x", collapsed: true },
        {},
      ],
      FOLDERS,
    ),
    write("DELETE /api/study/folders/$id", folder, undefined, FOLDERS),
    write(
      "PUT /api/study/decks/$id/folder",
      each("/api/study/decks", "/folder", DECKS),
      (world) => [
        { folderId: at(world, "f1") },
        { folderId: null },
        { folderId: "nothing" },
        { folderId: "a b" },
        {},
      ],
      FOLDERS,
    ),
    {
      endpoint: "GET /api/study/cards/$id/history",
      paths: each("/api/study/cards", "/history", CARDS),
      before: reset,
    },
    write(
      "POST /api/study/cards/$id/restart",
      each("/api/study/cards", "/restart", CARDS),
      undefined,
      REVIEWS,
    ),
    write(
      "PUT /api/study/cards/$id/suspend",
      each("/api/study/cards", "/suspend", CARDS),
      [{ suspended: true }, { suspended: false }, {}],
      REVIEWS,
    ),
    {
      endpoint: "GET /api/study/decks/$id/tests",
      paths: each("/api/study/decks", "/tests", DECKS),
      before: reset,
    },
    {
      // The result's id comes from a sequence, which each request moves on.
      unstable: ["id"],
      ...write(
        "POST /api/study/decks/$id/tests",
        each("/api/study/decks", "/tests", DECKS),
        (world) => {
          const taken = {
            total: 2,
            correct: 1,
            kinds: ["written"],
            durationMs: 1e9,
            missedCardIds: [at(world, "c1"), at(world, "c1")],
            seed: 1,
          };
          return [
            taken,
            { ...taken, total: 100 },
            { ...taken, correct: 3 },
            { ...taken, correct: 2 },
            { ...taken, missedCardIds: [at(world, "note")] },
            { ...taken, kinds: ["written", "written"] },
            { ...taken, durationMs: -1 },
            { ...taken, seed: 2 ** 31 },
          ];
        },
        TESTS,
      ),
    },
  ],
};
