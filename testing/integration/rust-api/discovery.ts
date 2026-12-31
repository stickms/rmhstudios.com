import type { Domain, World } from "./cases";
import { ago, put } from "./put";

/** The alerts that a write adds or drops, put back. */
const alertWrite = {
  async before({ db, ids }: World) {
    await db.query(
      `delete from custom_feed where "ownerId" = any($1) and kind = 'alert' and name <> 'n'`,
      [Object.values(ids)],
    );
    await db.query(
      `insert into custom_feed (id, "ownerId", name, kind, query, "updatedAt") values ($1, $2, 'n', 'alert', 'word "0"', now())
       on conflict do nothing`,
      [`${ids.member}-alert20`, ids.member],
    );
  },
  rows: ({ ids }: World) => [
    {
      text: `select "ownerId", kind, name, query, anchor, notify, tags, keywords, types, "isPublic", visibility::text,
             pinned, "subscriberCount" from custom_feed where "ownerId" = any($1) order by 1, 2, 3, 4`,
      values: [Object.values(ids)],
    },
  ],
};

export const discovery: Domain = {
  name: "discovery",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const at = (name: string) => `${member}-${name}`;
    const updatedAt = new Date();
    const old = `old_${member.toLowerCase()}`;
    const fresh = `new_${member.toLowerCase()}`;
    await put(world, "hashtag", [
      { id: at("old"), tag: old, createdAt: ago(30), updatedAt },
      { id: at("new"), tag: fresh, createdAt: ago(2), updatedAt },
      {
        id: at("none"),
        tag: `none_${member.toLowerCase()}`,
        createdAt: ago(2),
        updatedAt,
      },
    ]);
    // What a stranger may not read comes first, so that it would show.
    const posts: Record<string, unknown>[] = [
      { audience: "FOLLOWERS" },
      { deletedAt: updatedAt },
      { communityId: at("open") },
      { unlockPrice: 5 },
      { unlockPrice: 0, content: `  a \n\t b${"é".repeat(133)}👍👍👍` },
      { userId: banned, contentWarning: " Spoilers ", content: "secret" },
      { userId: member, contentWarning: "  ", content: "shown" },
      { content: "the fourth" },
    ];
    await put(
      world,
      "rmheet",
      posts.map((post, n) => ({
        id: at(`why${n}`),
        userId: other,
        content: `Not for all ${n}`,
        createdAt: ago(6, -n),
        updatedAt,
        ...post,
      })),
    );
    await put(world, "post_hashtag", [
      ...posts.map((_, n) => ({
        id: at(`why${n}`),
        hashtagId: at("old"),
        rmheetId: at(`why${n}`),
        createdAt: ago(6, -n),
      })),
      ...["plain", "media", "warned", "poll-open"].map((name) => ({
        id: at(`why-${name}`),
        hashtagId: at("old"),
        rmheetId: at(name),
        createdAt: ago(0, 60),
      })),
      {
        id: at("why-older"),
        hashtagId: at("old"),
        rmheetId: at("ended"),
        createdAt: ago(7.5),
      },
      {
        id: at("why-new"),
        hashtagId: at("new"),
        rmheetId: at("plain"),
        createdAt: ago(0, 5),
      },
      {
        id: at("why-early"),
        hashtagId: at("new"),
        rmheetId: at("media"),
        createdAt: ago(3),
      },
    ]);
    await put(world, "memories_opt_in", [
      { userId: member },
      { userId: banned },
    ]);
    await put(world, "custom_feed", [
      ...Array.from({ length: 12 }, (_, n) => ({
        id: at(`alert${String(20 - n)}`),
        ownerId: member,
        name: "n",
        kind: "alert",
        query: n === 3 ? null : `word "${n}"`,
        createdAt: ago(5, n >> 1),
        updatedAt,
      })),
      {
        id: at("feed"),
        ownerId: member,
        name: "n",
        kind: "feed",
        query: "q",
        updatedAt,
      },
      {
        id: at("theirs"),
        ownerId: other,
        name: "n",
        kind: "alert",
        query: "theirs",
        updatedAt,
      },
    ]);
    await put(world, "watch", [
      {
        id: at("w1"),
        userId: member,
        kind: "community",
        targetId: "a b",
        level: "all",
      },
      {
        id: at("w2"),
        userId: member,
        kind: "build",
        targetId: "a b",
        level: "important",
      },
      {
        id: at("w3"),
        userId: member,
        kind: "market",
        targetId: "a b",
        level: "some",
      },
      {
        id: at("w4"),
        userId: admin,
        kind: "market",
        targetId: "a b",
        level: "all",
      },
    ]);
    return { old, fresh };
  },
  cases: [
    {
      endpoint: "GET /api/discovery/trending/$tag",
      paths: ({ ids, seeded }) => [
        `/api/discovery/trending/${seeded.old}`,
        `/api/discovery/trending/%20%23${seeded.old!.toUpperCase()}`,
        `/api/discovery/trending/${seeded.fresh}`,
        `/api/discovery/trending/none_${ids.member}`,
        "/api/discovery/trending/nothing-at-all",
        "/api/discovery/trending/%23",
        `/api/discovery/trending/${"a".repeat(60)}`,
        `/api/discovery/trending/%23%23${seeded.old}`,
      ],
      // Node's router loses the spaces that a path ends with.
      nodes: ({ seeded }) => [`/api/discovery/trending/${seeded.old}%20`],
    },
    {
      endpoint: "GET /api/discovery/memories",
      paths: ["/api/discovery/memories"],
    },
    { endpoint: "GET /api/discovery/alerts", paths: ["/api/discovery/alerts"] },
    {
      endpoint: "GET /api/discovery/watch",
      paths: [
        "kind=community&targetId=a%20b",
        "kind=build&targetId=%20a%20b%C2%A0",
        "kind=market&targetId=a%20b",
        "kind=market&targetId=nothing",
        "kind=build",
        "targetId=a",
        "kind=user&targetId=a",
        "kind=build&targetId=%20",
        `kind=build&targetId=${"x".repeat(200)}`,
        `kind=build&targetId=${"x".repeat(201)}`,
        "",
      ].map((query) => `/api/discovery/watch?${query}`),
    },
    { endpoint: "GET /api/discovery/today", paths: ["/api/discovery/today"] },
    {
      endpoint: "POST /api/discovery/alerts",
      ...alertWrite,
      paths: ["/api/discovery/alerts"],
      bodies: [
        { query: 'slice "it charts" -leak' },
        { query: "  Café #Tag  " },
        { query: "-only -these" },
        { query: "!!! ?" },
        { query: '"' + "x".repeat(70) + '" y' },
        { query: 'word "1"' },
        { query: "a" },
        { query: "x".repeat(81) },
        { query: 3 },
        {},
        "no",
      ],
    },
    {
      endpoint: "DELETE /api/discovery/alerts",
      ...alertWrite,
      paths: ({ ids }) => [
        `/api/discovery/alerts?id=${ids.member}-alert20`,
        `/api/discovery/alerts?id=${ids.member}-theirs`,
        `/api/discovery/alerts?id=${ids.member}-feed`,
        "/api/discovery/alerts?id=",
        "/api/discovery/alerts",
      ],
    },
    {
      endpoint: "PUT /api/discovery/memories",
      paths: ["/api/discovery/memories"],
      bodies: [{ enabled: true }, { enabled: false }, { enabled: 1 }, {}],
      before: async ({ db, ids }) => {
        await db.query(`delete from memories_opt_in where "userId" = $1`, [
          ids.other,
        ]);
      },
      rows: ({ ids }) => [
        {
          text: `select "userId", "lastDay" from memories_opt_in where "userId" = any($1) order by 1`,
          values: [Object.values(ids)],
        },
      ],
    },
    {
      endpoint: "PUT /api/discovery/watch",
      paths: ["/api/discovery/watch"],
      bodies: ({ ids }) => [
        { kind: "community", targetId: `${ids.member}-open`, level: "all" },
        { kind: "community", targetId: `${ids.member}-closed`, level: "all" },
        { kind: "community", targetId: "none", level: "important" },
        { kind: "community", targetId: "a b", level: "nothing" },
        { kind: "build", targetId: "none", level: "all" },
        { kind: "market", targetId: "badge.star", level: "important" },
        { kind: "market", targetId: " badge.star ", level: "all" },
        { kind: "market", targetId: "nothing", level: "all" },
        { kind: "market", targetId: "a b", level: "nothing" },
        { kind: "user", targetId: "a", level: "all" },
        { kind: "build", targetId: "a", level: "some" },
        {},
      ],
      before: async ({ db, ids }) => {
        await db.query(
          `delete from watch where "userId" = any($1) and "targetId" <> 'a b'`,
          [Object.values(ids)],
        );
        await db.query(
          `update watch set level = case kind when 'community' then 'all' else 'important' end
           where "userId" = $1 and kind <> 'market'`,
          [ids.member],
        );
        await db.query(
          `insert into watch (id, "userId", kind, "targetId", level) values ($1, $2, 'community', 'a b', 'all')
           on conflict do nothing`,
          [`${ids.member}-w1`, ids.member],
        );
        await db.query(
          `insert into watch (id, "userId", kind, "targetId", level) values ($1, $2, 'market', 'a b', 'some')
           on conflict do nothing`,
          [`${ids.member}-w3`, ids.member],
        );
      },
      rows: ({ ids }) => [
        {
          text: `select "userId", kind, "targetId", level from watch where "userId" = any($1) order by 1, 2, 3`,
          values: [Object.values(ids)],
        },
      ],
    },
  ],
};
