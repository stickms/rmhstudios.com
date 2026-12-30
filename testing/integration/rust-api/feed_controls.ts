import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-fc-${name}`;
const tag = ({ ids }: World, name: string) =>
  `fc${name}_${ids.member.toLowerCase()}`;

/** `member` turned off the reposts of more than a page of people, and keeps three signals. */
async function restore(world: World) {
  const { db, ids } = world;
  await db.query(`delete from repost_mute where "targetId" like $1`, [
    `${ids.member}-fc-%`,
  ]);
  await put(
    db,
    "repost_mute",
    Array.from({ length: 53 }, (_, i) => ({
      id: id(world, `m${i}`),
      userId: ids.member,
      targetId: id(world, `p${i}`),
      createdAt: ago((i >> 1) + 1, "day"),
    })),
  );
  await db.query(
    `delete from feed_signal where "targetId" like $1 or "targetId" = $2`,
    [`fc%`, id(world, "p1")],
  );
  await put(db, "feed_signal", [
    { userId: ids.member, kind: "mute_tag", targetId: tag(world, "muted") },
    {
      userId: ids.member,
      kind: "follow_tag",
      targetId: tag(world, "followed"),
    },
    { userId: ids.member, kind: "less_author", targetId: id(world, "p1") },
  ]);
}

const signalRows = (world: World) => [
  {
    text: `select "userId", kind, "targetId" from feed_signal where "targetId" like 'fc%' or "targetId" like $1 order by 1, 2, 3`,
    values: [`${world.ids.member}-fc-%`],
  },
];

export const feedControls: Domain = {
  name: "feed_controls",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(
      db,
      Array.from({ length: 56 }, (_, i) => ({
        id: at(`p${i}`),
        name: `Fcq ${i % 7} ${i % 2 ? "É" : "e"}`,
        // Handles that sort otherwise by their bytes than as words.
        handle: `${i % 3 ? "Fcq" : "fcq"}${i % 5 ? "_" : ""}${i}x${ids.member.toLowerCase().slice(-6)}`,
        followerCount: i,
        deletionScheduledAt: i === 7 ? new Date() : null,
      })),
    );
    await put(db, "user_block", [
      { id: at("b"), blockerId: at("p2"), blockedId: ids.member },
    ]);
    await put(db, "follow", [
      { id: at("f1"), followerId: ids.member, followingId: at("p4") },
      { id: at("f2"), followerId: at("p4"), followingId: ids.member },
      { id: at("f3"), followerId: ids.member, followingId: at("p5") },
      { id: at("f4"), followerId: at("p6"), followingId: ids.member },
    ]);
    await put(
      db,
      "hashtag",
      ["a", "a_", "ab", "b"].map((name, i) => ({
        id: at(`h${i}`),
        tag: tag(world, name),
        postCount: 10 - (i >> 1),
        updatedAt: new Date(),
      })),
    );
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/feed/signal",
      before: restore,
      fresh: true,
      paths: ["/api/feed/signal"],
      anyOrder: ["lessAuthors", "mutedTags", "followedTags"],
    },
    ...["POST", "DELETE"].map((method) => ({
      endpoint: `${method} /api/feed/signal`,
      before: restore,
      paths: ["/api/feed/signal"],
      bodies: (world: World) => [
        { kind: "mute_tag", targetId: tag(world, "muted") },
        {
          kind: "mute_tag",
          targetId: `  #${tag(world, "NEW").toUpperCase()} `,
        },
        { kind: "follow_tag", targetId: tag(world, "followed") },
        { kind: "less_author", targetId: id(world, "p1") },
        { kind: "less_author", targetId: id(world, "p3") },
        { kind: "other", targetId: "x" },
        { kind: "mute_tag", targetId: "  " },
        { kind: "mute_tag", targetId: "x".repeat(65) },
        {},
      ],
      rows: signalRows,
    })),
    {
      endpoint: "GET /api/feed/repost-mutes",
      before: restore,
      paths: (world) => {
        const cursor = Buffer.from(
          JSON.stringify({ t: ago(20, "day").toISOString(), i: "x" }),
        ).toString("base64url");
        return [
          "/api/feed/repost-mutes",
          `/api/feed/repost-mutes?cursor=${cursor}`,
          "/api/feed/repost-mutes?q=fcq%203",
          "/api/feed/repost-mutes?q=_",
          "/api/feed/repost-mutes?q=nothing-like-it",
          `/api/feed/repost-mutes?q=${"x".repeat(81)}`,
          `/api/feed/repost-mutes?target=${id(world, "p1")}`,
          `/api/feed/repost-mutes?target=${id(world, "p55")}`,
          "/api/feed/repost-mutes?target=",
        ];
      },
    },
    {
      endpoint: "POST /api/feed/repost-mutes",
      before: restore,
      paths: ["/api/feed/repost-mutes"],
      bodies: (world) => [
        { targetUserId: id(world, "p1"), off: true },
        { targetUserId: id(world, "p1"), off: false },
        { targetUserId: id(world, "p55"), off: true },
        { targetUserId: id(world, "p2"), off: true },
        { targetUserId: world.ids.member, off: true },
        { targetUserId: "deleted-user", off: true },
        { targetUserId: "nobody-at-all", off: true },
        { targetUserId: "", off: true },
        { targetUserId: id(world, "p1"), off: "yes" },
        {},
      ],
      rows: (world) => [
        {
          text: `select "userId", "targetId" from repost_mute where "targetId" like $1 order by 1, 2`,
          values: [`${world.ids.member}-fc-%`],
        },
      ],
    },
    {
      endpoint: "GET /api/feed/hashtag-search",
      paths: (world) => [
        "/api/feed/hashtag-search",
        ...["a", "a_", "A", "%", "nothing-like-it"].map(
          (q) =>
            `/api/feed/hashtag-search?q=${encodeURIComponent(q.length > 3 ? q : `fc${q}`)}`,
        ),
        `/api/feed/hashtag-search?q=%20${tag(world, "a").toUpperCase()}%20`,
      ],
    },
    {
      endpoint: "GET /api/feed/mention-search",
      before: restore,
      fresh: true,
      paths: [
        "",
        "?q=",
        "?q=fcq",
        "?q=%40FCQ",
        "?q=fcq%203",
        "?q=%C3%89",
        "?q=_",
        "?q=%25",
        "?q=nothing-like-it",
      ].map((query) => `/api/feed/mention-search${query}`),
    },
  ],
};
