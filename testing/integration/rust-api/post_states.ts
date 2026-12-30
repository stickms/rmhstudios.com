import type { Domain, World } from "./cases";
import { ago, put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-ps-${name}`;
const mine = (world: World) => `${world.ids.member}-ps-%`;

const POSTS = [
  "one",
  "two",
  "three",
  "four",
  "theirs",
  "private",
  "segment",
  "community",
  "gone",
  "over",
  "nothing",
];
const paths =
  (tail: string, posts = POSTS) =>
  (world: World) =>
    posts.map((post) => `/api/rmharks/${id(world, post)}/${tail}`);

/** Three pins, in an order that is not that of their ids, and the notices and votes as they were. */
async function restore(world: World) {
  const { db, ids } = world;
  await db.query(
    `update rmheet set "pinnedAt" = case id when $2 then '2026-01-02'::timestamp when $3 then '2026-01-01'::timestamp when $4 then '2026-01-03'::timestamp end,
      "takeAgreeCount" = 2, "takeDisagreeCount" = 1 where id like $1`,
    [mine(world), id(world, "one"), id(world, "two"), id(world, "three")],
  );
  await db.query(`delete from conversation_pref where "scopeKey" like $1`, [
    `post:${mine(world)}`,
  ]);
  await put(db, "conversation_pref", [
    {
      userId: ids.other,
      scopeKey: `post:${id(world, "one")}`,
      mentionsOnly: true,
      updatedAt: ago(1, "day"),
    },
    {
      userId: ids.admin,
      scopeKey: `post:${id(world, "one")}`,
      muteUntil: new Date("9999-12-31T00:00:00Z"),
      updatedAt: ago(1, "day"),
    },
    {
      userId: ids.member,
      scopeKey: `post:${id(world, "theirs")}`,
      muteUntil: new Date("2099-01-01T00:00:00Z"),
      updatedAt: ago(1, "day"),
    },
  ]);
  await db.query(`delete from rmheet_take_vote where "rmheetId" like $1`, [
    mine(world),
  ]);
  await put(db, "rmheet_take_vote", [
    {
      id: id(world, "v"),
      rmheetId: id(world, "one"),
      userId: ids.other,
      agree: false,
    },
  ]);
  await db.query(
    `update rmheet_poll set "closesAt" = case when id like '%-timed' then '2098-12-10'::timestamp when id like '%-long' then '2099-01-02'::timestamp
      when id like '%-over' then 'epoch'::timestamp end, "closedAt" = null, "extendedAt" = null where id like $1`,
    [mine(world)],
  );
}

const rows = (world: World) => {
  const values = [mine(world)];
  return [
    {
      text: `select id, "pinnedAt" is not null as pinned, "takeAgreeCount", "takeDisagreeCount" from rmheet where id like $1 order by "pinnedAt" nulls last, id`,
      values,
    },
    {
      text: `select "userId", "scopeKey", "muteUntil" > now() as muted, "muteUntil" > '9000-01-01' as forever, "mentionsOnly", pinned from conversation_pref where "scopeKey" like 'post:' || $1 order by 1, 2`,
      values,
    },
    {
      text: `select "rmheetId", "userId", agree from rmheet_take_vote where "rmheetId" like $1 order by 1, 2`,
      values,
    },
    {
      text: `select id, "closesAt" > 'epoch' as closes, "closesAt"::date::text as day, "closedAt" is not null as closed, "extendedAt" is not null as extended from rmheet_poll where id like $1 order by id`,
      values,
    },
  ];
};

const POLLS = [
  "timed",
  "long",
  "open",
  "over",
  "theirs",
  "gone",
  "plain",
  "nothing",
];
const polls = (tail: string) => (world: World) =>
  POLLS.map((name) => `/api/rmharks/${id(world, `poll-${name}`)}/poll/${tail}`);

export const postStates: Domain = {
  name: "post_states",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    const post = (
      name: string,
      userId: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId,
      content: `Post ${name}`,
      createdAt: ago(3, "day"),
      updatedAt: new Date(),
      ...more,
    });
    await put(db, "rmheet", [
      post("one", ids.member, { isTake: true }),
      post("two", ids.member),
      post("three", ids.member),
      post("four", ids.member),
      post("theirs", ids.other, { isTake: true }),
      post("private", ids.other, { isTake: true, audience: "PRIVATE" }),
      post("segment", ids.member, { threadRootId: at("one") }),
      post("community", ids.member, { communityId: `${ids.member}-open` }),
      post("gone", ids.member, { deletedAt: new Date(0), isTake: true }),
      post("over", ids.member, { expiresAt: new Date(0) }),
    ]);
    for (const name of POLLS.filter((name) => name !== "nothing")) {
      await put(db, "rmheet", [
        post(`poll-${name}`, name === "theirs" ? ids.other : ids.member, {
          deletedAt: name === "gone" ? new Date(0) : null,
          createdAt: new Date("2098-12-04T12:00:00Z"),
        }),
      ]);
      if (name !== "plain")
        await put(db, "rmheet_poll", [
          {
            id: at(`p-${name}`),
            rmheetId: at(`poll-${name}`),
            question: "Which?",
            createdAt: new Date("2098-12-04T12:00:00Z"),
          },
        ]);
    }
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/rmharks/$id/mute",
      before: restore,
      paths: paths("mute"),
    },
    {
      endpoint: "PUT /api/rmharks/$id/mute",
      before: restore,
      paths: paths("mute", [
        "one",
        "segment",
        "theirs",
        "private",
        "gone",
        "nothing",
      ]),
      bodies: [
        { choice: "mentions" },
        { choice: "24h" },
        { choice: "7d" },
        { choice: "forever" },
        { choice: "1h" },
        {},
      ],
      rows,
      // A day or a week from now.
      unstable: ["muteUntil"],
    },
    {
      endpoint: "DELETE /api/rmharks/$id/mute",
      before: restore,
      paths: paths("mute", [
        "one",
        "segment",
        "theirs",
        "private",
        "gone",
        "nothing",
      ]),
      rows,
    },
    {
      endpoint: "GET /api/rmharks/$id/pin",
      before: restore,
      paths: paths("pin"),
    },
    {
      endpoint: "POST /api/rmharks/$id/pin",
      before: restore,
      paths: paths("pin"),
      rows,
    },
    {
      endpoint: "POST /api/rmharks/$id/pin/move",
      before: restore,
      paths: paths("pin/move"),
      bodies: [
        { direction: "up" },
        { direction: "down" },
        { direction: "left" },
        {},
      ],
      rows,
    },
    // It ends now.
    {
      endpoint: "POST /api/rmharks/$id/poll/end",
      before: restore,
      paths: polls("end"),
      rows,
      unstable: ["closesAt"],
    },
    {
      endpoint: "POST /api/rmharks/$id/poll/extend",
      before: restore,
      paths: polls("extend"),
      bodies: [
        { days: 1 },
        { days: 3 },
        { days: 7 },
        { days: 2 },
        { days: "1" },
        { days: 1, more: 1 },
        {},
      ],
      rows,
    },
    {
      endpoint: "GET /api/rmharks/$id/take",
      before: restore,
      paths: paths("take"),
    },
    {
      endpoint: "POST /api/rmharks/$id/take",
      before: restore,
      paths: paths("take", [
        "one",
        "theirs",
        "private",
        "two",
        "gone",
        "nothing",
      ]),
      bodies: [{ vote: "agree" }, { vote: "disagree" }, { vote: "yes" }, {}],
      rows,
    },
  ],
};
