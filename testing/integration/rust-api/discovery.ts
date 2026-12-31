import type { Domain } from "./cases";
import { ago, put } from "./put";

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
  ],
};
