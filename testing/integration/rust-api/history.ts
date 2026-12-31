import type { Case, Domain } from "./cases";
import { ago, put } from "./put";

/** One entry of the member, one of the other, and nothing paused. */
const two: Case["before"] = async ({ db, ids }) => {
  await db.query(`delete from history_entry where id like 'w-%'`);
  await db.query(
    `delete from history_entry where "userId" = $1 and "entityId" like 'w%'`,
    [ids.member],
  );
  await db.query(
    `insert into history_entry (id, "userId", "entityType", "entityId", position, "updatedAt") values ('w-1', $1, 'news', 'w-seen', 5, '2020-01-01'), ('w-2', $2, 'news', 'w-theirs', 5, '2020-01-01')`,
    [ids.banned, ids.other],
  );
};
const entries: Case["rows"] = ({ ids }) => [
  {
    text: `select "userId", "entityType", "entityId", position, duration, "updatedAt" from history_entry where "userId" = any($1) and "entityId" like 'w%' order by 1, 2, 3`,
    values: [Object.values(ids)],
  },
];

const writes: Case[] = [
  {
    endpoint: "DELETE /api/history",
    paths: ["/api/history"],
    before: two,
    rows: entries,
  },
  {
    endpoint: "DELETE /api/history/$id",
    paths: ["/api/history/w-1", "/api/history/w-2", "/api/history/none"],
    before: two,
    rows: entries,
  },
  {
    endpoint: "PUT /api/history",
    paths: ["/api/history"],
    bodies: [{ paused: true }, { paused: false }, { paused: 1 }, {}],
    rows: ({ ids }) => [
      {
        text: 'select "userId", "historyPaused" from user_profile where "userId" = any($1) order by 1',
        values: [[ids.member, ids.admin]],
      },
    ],
  },
  {
    endpoint: "POST /api/history/beat",
    paths: ["/api/history/beat"],
    bodies: [
      { entityType: "news", entityId: "w-seen" },
      { entityType: "news", entityId: "w-new", position: 3, duration: 9 },
      { entityType: "news", entityId: "w-new", position: 0 },
      { entityType: "news", entityId: "w-new", position: 10, duration: 9 },
      { entityType: "news", entityId: "w-new", position: 1.5 },
      { entityType: "news", entityId: "w-new", duration: 172801 },
      { entityType: "other", entityId: "w-new" },
      { entityType: "news", entityId: "" },
      {},
    ],
    before: two,
    rows: entries,
  },
];

export const history: Domain = {
  name: "history",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const at = (name: string) => `${member}-${name}`;
    const updatedAt = new Date();
    await world.db.query(
      'update user_profile set "historyPaused" = true where "userId" = $1',
      [other],
    );
    await put(world, "Song", [
      {
        id: at("song"),
        duration: 1,
        audioUrl: "a",
        uploadedBy: member,
        title: 'A "song"',
        artist: "Somebody",
        coverUrl: "/s.png",
        updatedAt,
      },
    ]);
    const visit = (
      name: string,
      entityType: string,
      entityId: string,
      minutes: number,
      more = {},
    ) => ({
      id: at(`v-${name}`),
      userId: member,
      entityType,
      entityId,
      updatedAt: ago(1, minutes),
      ...more,
    });
    await put(world, "history_entry", [
      visit("song", "song", at("song"), 1, { position: 40, duration: 100 }),
      visit("no-song", "song", "gone", 1),
      visit("video", "tube_video", "é b", 2, { position: 0 }),
      visit("game", "game", "vega", 3),
      visit("app", "game", "rmhtube", 3),
      visit("no-game", "game", "gone", 3),
      visit("news", "news", "some-news", 4),
      visit("other", "other", "vega", 4),
      visit("book", "library_doc", at("book"), 5, { position: 3, duration: 9 }),
      visit("plain-book", "library_doc", at("plain-book"), 5),
      visit("hidden-book", "library_doc", at("hidden-book"), 5),
      visit("game-of-other", "game", "portal", 1, { userId: other }),
      ...Array.from({ length: 45 }, (_, n) =>
        visit(`a${n}`, "news", `n${n}`, n >> 2, { userId: admin }),
      ),
    ]);

    const draft = (
      name: string,
      content: string,
      minutes: number,
      more = {},
    ) => ({
      id: at(name),
      userId: member,
      content,
      updatedAt: ago(1, minutes),
      ...more,
    });
    // `scheduled` ones are far off, so that no list of them publishes any.
    await put(world, "scheduled_post", [
      draft("d1", `  Two \n words${" é".repeat(28)} 👍👍👍👍`, 0.5),
      draft("d2", "y".repeat(70), 1.5, {
        scheduledAt: new Date("2099-05-06T07:08:09Z"),
      }),
      draft("d3", " \n ", 2.5),
      draft("d4", "Published", 2.6, { publishedId: at("plain") }),
      draft("d5", "Not mine", 1, { userId: banned }),
    ]);

    const deck = (name: string, more = {}) => ({
      id: at(name),
      userId: other,
      title: `Deck ${name}`,
      updatedAt,
      ...more,
    });
    await put(world, "flashcard_deck", [
      deck("own", { userId: member }),
      deck("public", { isPublic: true, title: "Déck" }),
      deck("private"),
      deck("edited"),
      deck("invited"),
      deck("blank", { userId: member, title: " " }),
      deck("full", { userId: member }),
    ]);
    await put(world, "deck_editor", [
      {
        deckId: at("edited"),
        userId: member,
        invitedById: other,
        status: "accepted",
      },
      {
        deckId: at("edited"),
        userId: banned,
        invitedById: other,
        status: "accepted",
      },
      {
        deckId: at("invited"),
        userId: member,
        invitedById: other,
        status: "pending",
      },
    ]);
    const card = (name: string, deckId: string, more = {}) => ({
      id: at(name),
      deckId: at(deckId),
      front: "f",
      back: "b",
      ...more,
    });
    await put(world, "flashcard", [
      card("k1", "own"),
      card("k2", "own"),
      card("k3", "own", { kind: "cloze" }),
      card("k4", "own", { kind: "cloze", sourceId: at("k3"), clozeIndex: 1 }),
      card("k5", "public"),
      card("k6", "private"),
      card("k7", "edited"),
      card("k8", "invited"),
      card("k9", "blank"),
      card("k10", "full", { kind: "occlusion" }),
    ]);
    const review = (name: string, userId: string, more = {}) => ({
      id: at(`r-${name}-${userId}`),
      userId,
      cardId: at(name),
      dueAt: ago(1),
      updatedAt: ago(1, 3),
      ...more,
    });
    await put(world, "flashcard_review", [
      review("k1", member),
      review("k2", member, { updatedAt: ago(0, 5) }),
      review("k4", member, { dueAt: ago(-1) }),
      review("k3", member, { suspendedAt: ago(1) }),
      review("k5", member),
      review("k6", member),
      review("k7", member),
      review("k8", member),
      review("k9", member),
      review("k10", member, { updatedAt: ago(2) }),
      review("k7", banned),
      review("k5", admin),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/history",
      paths: ({ ids }) =>
        [
          "",
          "type=game",
          "type=library_doc",
          "type=nothing",
          "type=&type=game",
          `cursor=${ids.member}-v-game`,
          `cursor=${ids.member}-v-a39`,
          `cursor=${ids.member}-v-a3&type=news`,
          "cursor=nothing",
          "cursor=",
        ].map((query) => `/api/history?${query}`),
    },
    {
      endpoint: "GET /api/history/resume",
      paths: [
        "",
        "limit=1",
        "limit=3",
        "limit=24",
        "limit=25",
        "limit=0",
        "limit=",
        "limit=2.5",
        "limit=x",
        "limit=x&limit=2",
      ].map((query) => `/api/history/resume?${query}`),
    },

    ...writes,
  ],
};
