/** Silencing a thread, pins, ending a poll, and what quotes a post. */
import type { Case, Domain, Ids, World } from "./cases";
import { ago, put } from "./put";

const at = (ids: Ids, name: string) => `${ids.member}-pa-${name}`;

const MINE = [
  "a",
  "b",
  "c",
  "d",
  "gone",
  "closed",
  "poll",
  "over",
  "untimed",
  "old",
  "expired",
];

async function seed(world: World) {
  const { db, ids } = world;
  const { member, other, admin } = ids;
  const updatedAt = new Date();
  const post = (
    name: string,
    userId: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(ids, name),
    userId,
    content: `Post ${name}`,
    updatedAt,
    createdAt: ago(1, Number(name.length)),
    ...more,
  });
  await put(world, "community", [
    {
      id: at(ids, "shut"),
      slug: at(ids, "shut").toLowerCase(),
      name: "Shut",
      isPrivate: true,
      createdById: other,
    },
  ]);
  await put(world, "rmheet", [
    ...MINE.map((name) =>
      post(name, member, {
        ...(name === "gone" ? { deletedAt: updatedAt } : {}),
        ...(name === "closed" ? { communityId: at(ids, "shut") } : {}),
        ...(name === "expired" ? { expiresAt: ago(1) } : {}),
      }),
    ),
    post("theirs", other),
    post("reply", other, { threadRootId: at(ids, "theirs") }),
    post("secret", other, { audience: "PRIVATE" }),
    post("hidden-away", other, { communityId: at(ids, "shut") }),
    post("quoted", member),
    // Thirty quote one post, two of one moment at a time, some of which the reader may not see.
    ...Array.from({ length: 30 }, (_, n) =>
      post(`q${n}`, [other, admin, member][n % 3], {
        originalId: at(ids, "quoted"),
        createdAt: ago(1, n >> 1),
        ...(n % 7 === 3 ? { audience: "PRIVATE" } : {}),
        ...(n % 11 === 5 ? { deletedAt: updatedAt } : {}),
      }),
    ),
    // Five quote one of those.
    ...Array.from({ length: 5 }, (_, n) =>
      post(`qq${n}`, n % 2 ? admin : other, {
        originalId: at(ids, "q0"),
        createdAt: ago(1, n),
      }),
    ),
  ]);
  await put(world, "rmheet_poll", [
    {
      id: at(ids, "p-open"),
      rmheetId: at(ids, "poll"),
      question: "?",
      closesAt: new Date(Date.now() + 86_400_000),
    },
    {
      id: at(ids, "p-over"),
      rmheetId: at(ids, "over"),
      question: "?",
      closesAt: ago(1),
    },
    { id: at(ids, "p-untimed"), rmheetId: at(ids, "untimed"), question: "?" },
    {
      id: at(ids, "p-old"),
      rmheetId: at(ids, "old"),
      question: "?",
      closesAt: new Date(Date.now() + 86_400_000),
      createdAt: ago(28),
    },
  ]);
  const comment = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(ids, name),
    rmheetId: at(ids, "a"),
    userId: other,
    content: name,
    updatedAt,
    ...more,
  });
  await put(world, "rmheet_comment", [
    comment("c1"),
    comment("c2", { parentId: at(ids, "c1") }),
    comment("c3", { hiddenAt: updatedAt }),
    comment("c4", { deletedAt: updatedAt }),
    comment("c5", { rmheetId: at(ids, "b") }),
  ]);
}

/** What the writes change, as it was. `pins` of the member's posts are pinned, in this order. */
const reset =
  (pins: string[]): Case["before"] =>
  async ({ db, ids }) => {
    const all = [...MINE, "theirs", "reply", "secret", "hidden-away"].map(
      (name) => at(ids, name),
    );
    await db.query(
      `update rmheet set "pinnedAt" = null, "pinnedCommentId" = null, "updatedAt" = '2020-01-01' where id = any($1)`,
      [all],
    );
    // Another domain may have pinned some of the member's, which a swap here would move.
    await db.query(`update rmheet set "pinnedAt" = null where "userId" = $1`, [
      ids.member,
    ]);
    await db.query(`update rmheet set "pinnedCommentId" = $2 where id = $1`, [
      at(ids, "b"),
      at(ids, "c5"),
    ]);
    for (const [n, name] of pins.entries()) {
      await db.query(`update rmheet set "pinnedAt" = $2 where id = $1`, [
        at(ids, name),
        new Date(Date.UTC(2026, 0, 1, n)),
      ]);
    }
    await db.query(
      `update rmheet_poll set "closedAt" = null, "extendedAt" = null,
       "closesAt" = case when id = $2 or id = $3 then $4::timestamp when id = $5 then '2026-01-01' end
       where id = any($1)`,
      [
        ["p-open", "p-over", "p-untimed", "p-old"].map((name) => at(ids, name)),
        at(ids, "p-open"),
        at(ids, "p-old"),
        "2030-01-01",
        at(ids, "p-over"),
      ],
    );
    await db.query(
      `update rmheet_poll set "createdAt" = '2029-12-30' where id = $1`,
      [at(ids, "p-open")],
    );
    await db.query(
      `update rmheet_poll set "createdAt" = '2029-12-03' where id = $1`,
      [at(ids, "p-old")],
    );
    await db.query(`delete from conversation_pref where "scopeKey" like $1`, [
      `post:${ids.member}-pa-%`,
    ]);
    await db.query(
      `insert into conversation_pref ("userId", "scopeKey", "muteUntil", "mentionsOnly", "updatedAt")
       values ($1, $2, '9999-12-31', false, now()), ($1, $3, '2020-01-01', true, now()), ($1, $4, '2099-01-01', false, now())`,
      [
        ids.member,
        `post:${at(ids, "a")}`,
        `post:${at(ids, "b")}`,
        `post:${at(ids, "secret")}`,
      ],
    );
  };

const rows: Case["rows"] = ({ ids }) => [
  {
    text: `select id, "pinnedAt", "pinnedCommentId", "updatedAt" from rmheet where id = any($1) order by id`,
    values: [[...MINE, "theirs"].map((name) => at(ids, name))],
  },
  {
    text: `select id, "closesAt", "closedAt", "extendedAt" from rmheet_poll where id like $1 order by id`,
    values: [`${ids.member}-pa-%`],
  },
  {
    text: `select "userId", "scopeKey", "muteUntil", "mentionsOnly" from conversation_pref where "scopeKey" like $1
      order by "userId", "scopeKey"`,
    values: [`post:${ids.member}-pa-%`],
  },
];

const PINS = ["a", "b"];
const each =
  (names: string[], tail: string) =>
  ({ ids }: World) =>
    [...names.map((name) => at(ids, name)), "none"].map(
      (id) => `/api/rmharks/${id}/${tail}`,
    );
const POSTS = [
  "a",
  "b",
  "c",
  "closed",
  "gone",
  "theirs",
  "reply",
  "secret",
  "hidden-away",
];
const junk = ["", "nonsense", "null", "[]", {}];

function write(
  endpoint: string,
  paths: Case["paths"],
  bodies?: Case["bodies"],
  pins = PINS,
): Case {
  return { endpoint, paths, bodies, rows, before: reset(pins) };
}

export const postActions: Domain = {
  name: "post-actions",
  async seed(world) {
    await seed(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/rmharks/$id/mute",
      paths: each(POSTS, "mute"),
      before: reset(PINS),
    },
    write(
      "PUT /api/rmharks/$id/mute",
      each(["a", "reply", "secret", "gone"], "mute"),
      [
        { choice: "mentions" },
        { choice: "forever" },
        { choice: "1y" },
        ...junk,
      ],
    ),
    // For a day or a week: the end moves with the clock, so it is compared to the hour.
    {
      ...write("PUT /api/rmharks/$id/mute", each(["a"], "mute"), [
        { choice: "24h" },
        { choice: "7d" },
      ]),
      unstable: ["muteUntil"],
      rows: ({ ids }) => [
        {
          text: `select "userId", "mentionsOnly", round(extract(epoch from "muteUntil" - (now() at time zone 'utc')) / 3600)
            from conversation_pref where "scopeKey" = $1 order by "userId"`,
          values: [`post:${at(ids, "a")}`],
        },
      ],
    },
    write(
      "DELETE /api/rmharks/$id/mute",
      each(["a", "reply", "secret", "gone"], "mute"),
    ),
    {
      endpoint: "GET /api/rmharks/$id/pin",
      paths: each(POSTS, "pin"),
      before: reset(PINS),
    },
    write("POST /api/rmharks/$id/pin", each(POSTS, "pin")),
    // Three are pinned, the most there may be. One that has expired is none of them.
    write("POST /api/rmharks/$id/pin", each(["a", "d"], "pin"), undefined, [
      "c",
      "a",
      "b",
      "expired",
    ]),
    write(
      "POST /api/rmharks/$id/pin/move",
      each(["a", "b", "c", "d", "gone", "theirs"], "pin/move"),
      [
        { direction: "up" },
        { direction: "down" },
        { direction: "left" },
        ...junk,
      ],
      ["a", "b", "c"],
    ),
    write(
      "PUT /api/rmharks/$id/pin-reply",
      each(["a", "b", "gone", "theirs"], "pin-reply"),
      ({ ids }) => [
        ...["c1", "c2", "c3", "c4", "c5"].map((name) => ({
          commentId: at(ids, name),
        })),
        { commentId: "none" },
        { commentId: "" },
        ...junk,
      ],
    ),
    write(
      "DELETE /api/rmharks/$id/pin-reply",
      each(["a", "b", "gone", "theirs"], "pin-reply"),
    ),
    write(
      "POST /api/rmharks/$id/poll/end",
      each(
        ["poll", "over", "untimed", "old", "a", "gone", "theirs"],
        "poll/end",
      ),
    ),
    write(
      "POST /api/rmharks/$id/poll/extend",
      each(["poll", "over", "untimed", "old", "a", "theirs"], "poll/extend"),
      [
        { days: 1 },
        { days: 3 },
        { days: 7 },
        { days: 2 },
        { days: "1" },
        { days: 1, more: 1 },
        ...junk,
      ],
    ),
    {
      endpoint: "GET /api/rmharks/$id/quotes",
      paths: ({ ids }) => {
        const of = (name: string, query = "") =>
          `/api/rmharks/${at(ids, name)}/quotes${query}`;
        const cursor = (name: string) =>
          Buffer.from(
            JSON.stringify({ t: "2026-01-01T00:00:00.000Z", i: name }),
          ).toString("base64url");
        return [
          of("quoted"),
          of("quoted", `?cursor=${cursor("x")}`),
          of("quoted", "?cursor="),
          of("q0"),
          of("theirs"),
          of("secret"),
          of("hidden-away"),
          of("gone"),
          "/api/rmharks/none/quotes",
          of("quoted", `?cursor=${"x".repeat(201)}`),
        ];
      },
    },
  ],
};
