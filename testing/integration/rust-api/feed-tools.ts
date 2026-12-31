/** Reminders, kept searches, what a member wants less of, whose reposts are off and the tags that are typed. */
import type { Case, Domain, Ids, World } from "./cases";
import { ago, put } from "./put";

const at = (ids: Ids, name: string) => `${ids.member}-ft-${name}`;
const mine = (ids: Ids) => [ids.member, ids.other, ids.banned];
const soon = new Date(Date.now() + 86_400_000);

async function seed(world: World) {
  const { db, ids } = world;
  const updatedAt = new Date();
  for (let n = 0; n < 60; n++) {
    await put(world, "user", [
      {
        id: at(ids, `u${n}`),
        name: n === 4 ? "100% _sure" : `Muted ${n}`,
        handle: `ftm${ids.member.slice(-6)}${n}`,
        updatedAt,
      },
    ]);
    await db.query(
      `insert into repost_mute (id, "userId", "targetId", "createdAt") values ($1, $2, $3, $4) on conflict do nothing`,
      [
        at(ids, `m${n}`),
        ids.member,
        at(ids, `u${n}`),
        new Date(Date.UTC(2026, 0, 1, n >> 1)),
      ],
    );
  }
  await put(world, "user", [{ id: at(ids, "free"), name: "Free", updatedAt }]);
  await db.query(
    `insert into user_block (id, "blockerId", "blockedId") values ($1, $2, $3) on conflict do nothing`,
    [at(ids, "b"), at(ids, "u59"), ids.member],
  );
  await put(
    world,
    "hashtag",
    Array.from({ length: 20 }, (_, n) => ({
      id: at(ids, `h${n}`),
      tag: `zzft${n}`,
      postCount: n >> 1,
      updatedAt,
    })),
  );
}

async function reset({ db, ids }: World) {
  const all = mine(ids);
  await db.query(`delete from reminder where "userId" = any($1)`, [all]);
  await db.query(
    `insert into reminder (id, "userId", kind, "targetId", label, url, note, "remindAt", "firedAt") values
     ($1, $4, 'post', 'p1', 'One', '/a', 'n', $5, null), ($2, $4, 'page', 'p2', 'Two "é"', '/b?c#d', null, $5, null),
     ($3, $4, 'event', 'p3', 'Fired', '/c', null, '2020-01-01', '2020-01-01')`,
    [at(ids, "r1"), at(ids, "r2"), at(ids, "r3"), ids.member, soon],
  );
  await db.query(`delete from notification where id = $1`, [at(ids, "n")]);
  await db.query(
    `insert into notification (id, "userId", type, read) values ($1, $2, 'SYSTEM', false)`,
    [at(ids, "n"), ids.member],
  );
  await db.query(
    `delete from custom_feed where "ownerId" = any($1) and kind = 'search'`,
    [all],
  );
  await db.query(
    `insert into custom_feed (id, "ownerId", kind, name, query, types, notify, "createdAt", "updatedAt") values
     ($1, $2, 'search', 'a', 'a', '{post}', false, '2026-01-01', '2020-01-01'),
     ($3, $4, 'search', 'b', 'b', '{}', true, '2026-01-01', '2020-01-01')`,
    [at(ids, "s1"), ids.member, at(ids, "s2"), ids.other],
  );
  // One member has as many searches as may be kept.
  await db.query(
    `insert into custom_feed (id, "ownerId", kind, name, query, "updatedAt")
     select $1 || n, $2, 'search', 'x', 'x', '2020-01-01' from generate_series(1, 25) as n`,
    [at(ids, "full-"), ids.banned],
  );
  await db.query(
    `delete from feed_signal where "userId" = any($1) and "targetId" like 'ft%'`,
    [all],
  );
  await db.query(
    `insert into feed_signal ("userId", kind, "targetId") values ($1, 'mute_tag', 'ftag'), ($1, 'less_author', 'ftsomebody')`,
    [ids.member],
  );
  await db.query(
    `delete from repost_mute where "userId" = $1 and "targetId" = $2`,
    [ids.member, at(ids, "free")],
  );
  await db.query(
    `insert into repost_mute (id, "userId", "targetId", "createdAt") values ($1, $2, $3, '2026-01-01') on conflict do nothing`,
    [at(ids, "m0"), ids.member, at(ids, "u0")],
  );
}

const rows: Case["rows"] = ({ ids }) => [
  {
    text: `select "userId", kind, "targetId", label, url, note, "remindAt", "firedAt" from reminder
      where "userId" = any($1) order by "userId", kind, "targetId"`,
    values: [mine(ids)],
  },
  {
    text: "select read from notification where id = $1",
    values: [at(ids, "n")],
  },
  {
    text: `select "ownerId", name, query, types, notify, tags, keywords from custom_feed
      where "ownerId" = any($1) and kind = 'search' order by "ownerId", query, notify`,
    values: [mine(ids)],
  },
  {
    text: `select "userId", kind, "targetId" from feed_signal where "userId" = any($1) order by 1, 2, 3`,
    values: [mine(ids)],
  },
  {
    text: `select "userId", "targetId" from repost_mute where "userId" = any($1) order by 1, 2`,
    values: [mine(ids)],
  },
];

const junk = ["", "nonsense", "null", "[]", {}];

function write(
  endpoint: string,
  paths: Case["paths"],
  bodies?: Case["bodies"],
): Case {
  return { endpoint, paths, bodies, rows, before: reset };
}

const reminder = (more: Record<string, unknown> = {}) => ({
  kind: "post",
  targetId: "new",
  label: "  Label ",
  url: "/post/1",
  remindAt: soon.toISOString(),
  ...more,
});

export const feedTools: Domain = {
  name: "feed-tools",
  async seed(world) {
    await seed(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/reminders",
      paths: ["/api/reminders"],
      before: reset,
      unstable: ["id"],
    },
    {
      ...write("POST /api/reminders", ["/api/reminders"], ({ ids }) => [
        reminder(),
        reminder({ targetId: "p1", note: "  " }),
        reminder({ kind: "event", targetId: "p3", note: "again" }),
        reminder({ kind: "notification", targetId: at(ids, "n") }),
        reminder({ remindAt: "2030-01-01T00:00:00Z" }),
        reminder({ remindAt: "2020-01-01T00:00:00Z" }),
        reminder({ remindAt: "2027-01-01T00:00:00+01:30" }),
        reminder({ remindAt: "tomorrow" }),
        reminder({ url: "//evil" }),
        reminder({ url: "/a b" }),
        reminder({ url: "https://evil" }),
        reminder({ label: "   " }),
        reminder({ label: "x".repeat(141) }),
        reminder({ targetId: "" }),
        reminder({ kind: "other" }),
        ...junk,
      ]),
      // A new row has an id of its own.
      unstable: ["id"],
    },
    write("DELETE /api/reminders/$id", ({ ids }) =>
      [at(ids, "r1"), at(ids, "r3"), "none"].map(
        (id) => `/api/reminders/${id}`,
      ),
    ),
    {
      ...write(
        "POST /api/search/saved",
        ["/api/search/saved"],
        [
          { query: " fish " },
          { query: "x".repeat(200), types: ["post", "user"], alerts: true },
          { query: "" },
          { query: "x".repeat(201) },
          { query: "a", types: Array.from({ length: 13 }, () => "x") },
          { query: "a", types: ["x".repeat(25)] },
          { query: "a", alerts: "yes" },
          ...junk,
        ],
      ),
      unstable: ["id"],
    },
    write(
      "PATCH /api/search/saved/$id",
      ({ ids }) =>
        [at(ids, "s1"), at(ids, "s2"), "none"].map(
          (id) => `/api/search/saved/${id}`,
        ),
      [{ alerts: true }, { alerts: false }, { alerts: 1 }, ...junk],
    ),
    write("DELETE /api/search/saved/$id", ({ ids }) =>
      [at(ids, "s1"), at(ids, "s2"), "none"].map(
        (id) => `/api/search/saved/${id}`,
      ),
    ),
    ...["POST", "DELETE"].map((method) =>
      write(
        `${method} /api/feed/signal`,
        ["/api/feed/signal"],
        [
          { kind: "mute_tag", targetId: " #FTag " },
          { kind: "follow_tag", targetId: "ftNew" },
          { kind: "less_author", targetId: " ftsomebody " },
          { kind: "less_author", targetId: "" },
          { kind: "other", targetId: "ft" },
          { kind: "mute_tag", targetId: "f".repeat(65) },
          ...junk,
        ],
      ),
    ),
    {
      endpoint: "GET /api/feed/repost-mutes",
      before: reset,
      paths: ({ ids }) => {
        const of = (query: string) => `/api/feed/repost-mutes?${query}`;
        const cursor = Buffer.from(
          JSON.stringify({ t: "2026-01-01T12:00:00.000Z", i: at(ids, "m24") }),
        ).toString("base64url");
        return [
          of(""),
          of(`cursor=${cursor}`),
          of(`cursor=${cursor}&q=muted%201`),
          of("q=muted%201"),
          of("q=%20MUTED%202%20"),
          of("q=100%25%20_"),
          of("q=_"),
          of("q=nobody"),
          of(`q=${"x".repeat(81)}`),
          of(`target=${at(ids, "u1")}`),
          of("target=none"),
          of("target="),
          of(`cursor=${"x".repeat(201)}`),
        ];
      },
    },
    write(
      "POST /api/feed/repost-mutes",
      ["/api/feed/repost-mutes"],
      ({ ids }) => [
        { targetUserId: at(ids, "free"), off: true },
        { targetUserId: at(ids, "u0"), off: true },
        { targetUserId: at(ids, "u0"), off: false },
        { targetUserId: at(ids, "u59"), off: true },
        { targetUserId: ids.member, off: true },
        { targetUserId: "deleted-user", off: true },
        { targetUserId: "none", off: true },
        { targetUserId: "none", off: false },
        { targetUserId: "", off: true },
        { targetUserId: "a" },
        ...junk,
      ],
    ),
    {
      endpoint: "GET /api/feed/hashtag-search",
      paths: [
        "",
        "?q=zzft",
        "?q=%20ZZFT1%20",
        "?q=zzft%25",
        "?q=zzft_",
        "?q=nothing-here",
        "?q=",
      ].map((query) => `/api/feed/hashtag-search${query}`),
    },
  ],
};
