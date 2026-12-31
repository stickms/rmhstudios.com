import type { Case, Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;

/** The lists a write changes, put back before each request. */
async function restore(world: World) {
  const { member, other } = world.ids;
  const feeds = [at(world, "w"), at(world, "w2"), at(world, "theirs")];
  await world.db.query(
    `delete from custom_feed where "ownerId" = any($1) and name like 'made %'`,
    [[member, other, world.ids.admin, world.ids.banned]],
  );
  await world.db.query(`delete from custom_feed where id = any($1)`, [feeds]);
  const updatedAt = ago(1, "day");
  await put(world.db, "custom_feed", [
    {
      id: feeds[0],
      ownerId: member,
      kind: "list",
      name: "made w",
      visibility: "UNLISTED",
      createdAt: ago(9, "day"),
      updatedAt,
    },
    {
      id: feeds[1],
      ownerId: member,
      kind: "list",
      name: "made w2",
      createdAt: ago(8, "day"),
      updatedAt,
    },
    {
      id: feeds[2],
      ownerId: other,
      kind: "list",
      name: "made theirs",
      visibility: "UNLISTED",
      createdAt: ago(7, "day"),
      updatedAt,
    },
  ]);
  await put(world.db, "custom_feed_member", [
    { feedId: feeds[0], userId: other, addedAt: ago(3, "day") },
    { feedId: feeds[2], userId: member, addedAt: ago(2, "day") },
  ]);
}

const rows: Case["rows"] = (world) => [
  {
    text: `select "ownerId", kind, name, description, visibility::text, pinned, tags, keywords from custom_feed
      where "ownerId" = any($1) and name like 'made %' order by 1, 2, 3, 4, 5, 6`,
    values: [Object.values(world.ids)],
  },
  {
    text: `select f.name, m."userId" from custom_feed_member m join custom_feed f on f.id = m."feedId"
      where f.name like 'made %' and f."ownerId" = any($1) order by 1, 2`,
    values: [Object.values(world.ids)],
  },
  {
    text: `select f.name, l."userId" from custom_feed_leave l join custom_feed f on f.id = l."feedId"
      where f."ownerId" = any($1) order by 1, 2`,
    values: [Object.values(world.ids)],
  },
];

const readPaths = (suffix: string) => (world: World) => [
  ...["public", "private", "unlisted", "published", "feed", "tagged"].map(
    (name) => `/api/lists/${at(world, name)}${suffix}`,
  ),
  `/api/lists/nothing${suffix}`,
];

export const lists: Domain = {
  name: "lists",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const id = (name: string) => `${member}-${name}`;
    const updatedAt = new Date();
    const feed = (name: string, extra: Record<string, unknown>) => ({
      id: id(name),
      ownerId: member,
      kind: "list",
      name: `The ${name} "list" 👍`,
      updatedAt,
      ...extra,
    });
    await people(world.db, [
      { id: id("blocker"), name: "Blocker", email: `${id("blocker")}@x.test` },
    ]);
    await put(world.db, "user_block", [
      { id: id("block"), blockerId: id("blocker"), blockedId: member },
    ]);
    await put(world.db, "custom_feed", [
      feed("public", {
        visibility: "PUBLIC",
        isPublic: true,
        createdAt: ago(5, "day"),
        description: "A bio",
      }),
      feed("private", { createdAt: ago(4, "day") }),
      feed("unlisted", {
        visibility: "UNLISTED",
        createdAt: ago(3, "day"),
        pinned: true,
      }),
      feed("published", { isPublic: true, createdAt: ago(2, "day") }),
      feed("feed", {
        kind: "feed",
        visibility: "PUBLIC",
        createdAt: ago(2, "day"),
      }),
      feed("tagged", {
        visibility: "PUBLIC",
        tags: ["x"],
        createdAt: ago(1, "day"),
      }),
      feed("others", {
        ownerId: other,
        visibility: "PUBLIC",
        createdAt: ago(1, "day"),
      }),
      feed("blockers", {
        ownerId: id("blocker"),
        visibility: "UNLISTED",
        createdAt: ago(1, "day"),
      }),
    ]);
    await put(world.db, "custom_feed_member", [
      { feedId: id("public"), userId: other, addedAt: ago(9, "minute") },
      { feedId: id("public"), userId: admin, addedAt: ago(8, "minute") },
      { feedId: id("public"), userId: banned, addedAt: ago(7, "minute") },
      { feedId: id("private"), userId: other, addedAt: ago(6, "minute") },
      { feedId: id("unlisted"), userId: other, addedAt: ago(5, "minute") },
      { feedId: id("published"), userId: member, addedAt: ago(4, "minute") },
      { feedId: id("tagged"), userId: member, addedAt: ago(3, "minute") },
      { feedId: id("others"), userId: member, addedAt: ago(3, "minute") },
      { feedId: id("blockers"), userId: member, addedAt: ago(2, "minute") },
      { feedId: id("others"), userId: admin, addedAt: ago(2, "minute") },
    ]);
    const posts: Record<string, unknown>[] = [
      {},
      { audience: "FOLLOWERS" },
      { deletedAt: updatedAt },
      { unlockPrice: 5, content: "paid for" },
      { unlockPrice: 0, content: "free" },
      { contentWarning: "  Spoilers ", content: "secret" },
      { contentWarning: "  ", content: "shown" },
      { userId: banned, content: "from a banned member" },
      { userId: admin },
      { userId: member },
      // More than a page of one member, two at one moment.
      ...Array.from({ length: 32 }, (_, n) => ({
        createdAt: ago(20 + (n >> 1), "minute"),
      })),
    ];
    await put(
      world.db,
      "rmheet",
      posts.map((post, n) => ({
        id: id(`p${String(n).padStart(2, "0")}`),
        userId: other,
        content: `In a list ${n}`,
        createdAt: ago(10, "minute"),
        updatedAt,
        ...post,
      })),
    );
    return { lists: member };
  },
  cases: [
    {
      endpoint: "GET /api/lists",
      paths: (world) => [
        "/api/lists",
        `/api/lists?member=${world.ids.other}`,
        "/api/lists?member=",
        "/api/lists?member=nobody",
      ],
    },
    { endpoint: "GET /api/lists/$id", paths: readPaths("") },
    {
      endpoint: "GET /api/lists/$id/feed",
      paths: (world) => [
        ...readPaths("/feed")(world),
        `/api/lists/${at(world, "public")}/feed?cursor=2000-01-01T00:00:00.000Z%7Cx`,
        `/api/lists/${at(world, "public")}/feed?cursor=nonsense`,
        `/api/lists/${at(world, "public")}/feed?cursor=${new Date(Date.now() - 25 * 60_000).toISOString()}%7Cz`,
      ],
    },
    {
      endpoint: "GET /api/lists/on",
      paths: [
        "/api/lists/on",
        "/api/lists/on?cursor=",
        "/api/lists/on?cursor=x",
        "/api/lists/on?cursor=2000-01-01T00:00:00.000Z%7Cx",
        "/api/lists/on?cursor=2999-01-01T00:00:00.000Z%7Cx",
        `/api/lists/on?cursor=${"x".repeat(101)}`,
      ],
    },
    {
      endpoint: "POST /api/lists",
      paths: ["/api/lists"],
      bodies: [
        { name: " made new " },
        { name: "made bio", bio: " b ", visibility: "UNLISTED" },
        { name: "made bad", visibility: "PUBLIC" },
        { name: "   " },
        { name: `made ${"x".repeat(50)}` },
        { name: "made x", bio: null },
        {},
        [],
      ],
      before: restore,
      rows,
      unstable: ["id"],
    },
    {
      endpoint: "PATCH /api/lists/$id",
      paths: (world) =>
        ["w", "theirs", "nothing"].map(
          (name) => `/api/lists/${at(world, name)}`,
        ),
      bodies: [
        { name: "made renamed" },
        { bio: null },
        { bio: " new bio " },
        { visibility: "PRIVATE", pinned: true },
        { pinned: false },
        {},
        { name: null },
        { visibility: "PUBLIC" },
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "DELETE /api/lists/$id",
      paths: (world) =>
        ["w", "theirs", "nothing"].map(
          (name) => `/api/lists/${at(world, name)}`,
        ),
      before: restore,
      rows,
    },
    {
      endpoint: "PUT /api/lists/$id/members",
      paths: (world) =>
        ["w", "theirs", "nothing"].map(
          (name) => `/api/lists/${at(world, name)}/members`,
        ),
      bodies: (world) => [
        { userId: world.ids.other },
        { userId: world.ids.admin },
        { userId: world.ids.banned },
        { userId: "nobody" },
        { userId: "" },
        {},
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "DELETE /api/lists/$id/members",
      paths: (world) =>
        ["w", "theirs", "nothing"].map(
          (name) => `/api/lists/${at(world, name)}/members`,
        ),
      bodies: (world) => [
        { userId: world.ids.other },
        { userId: world.ids.member },
        { userId: "nobody" },
        {},
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "POST /api/lists/$id/leave",
      paths: (world) =>
        ["w", "w2", "theirs", "nothing"].map(
          (name) => `/api/lists/${at(world, name)}/leave`,
        ),
      bodies: [{}],
      before: restore,
      rows,
    },
  ],
};
