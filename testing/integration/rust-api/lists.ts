import type { Domain, World } from "./cases";
import { insert } from "./insert";
import { ago, people } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-l-${name}`;

const lists = (world: World) => {
  const { ids } = world;
  const at = (name: string) => id(world, name);
  const list = (
    name: string,
    ownerId: string,
    age: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(name),
    ownerId,
    kind: "list",
    name: `${name} "q" é 🐈`,
    visibility: "PRIVATE",
    tags: [],
    keywords: [],
    createdAt: ago(age, "hour"),
    updatedAt: ago(age, "hour"),
    ...more,
  });
  return [
    list("private", ids.member, 1, { description: "mine", pinned: true }),
    list("unlisted", ids.member, 2, { visibility: "UNLISTED" }),
    list("empty", ids.member, 3),
    list("theirs", ids.other, 4),
    list("shared", ids.other, 5, { visibility: "UNLISTED" }),
    list("published", ids.other, 6, { isPublic: true }),
    list("blocker", at("blocker"), 7, { visibility: "UNLISTED" }),
    list("feed", ids.member, 8, { kind: "feed", visibility: "UNLISTED" }),
    // As many as a member may have, five of them pinned.
    ...Array.from({ length: 20 }, (_, i) =>
      list(`full${i}`, ids.admin, 10 + i, { pinned: i < 5 }),
    ),
  ];
};

const memberships = (world: World) => {
  const { ids } = world;
  const at = (name: string) => id(world, name);
  const on = (list: string, userId: string, age: number) => ({
    feedId: at(list),
    userId,
    addedAt: ago(age, "hour"),
  });
  return [
    on("private", at("a"), 1),
    on("private", at("b"), 2),
    on("private", ids.other, 3),
    on("unlisted", at("a"), 4),
    on("theirs", ids.member, 5),
    on("shared", ids.member, 6),
    on("shared", at("a"), 7),
    on("published", ids.member, 8),
    on("blocker", ids.member, 9),
    on("blocker", ids.other, 10),
    on("feed", ids.member, 11),
  ];
};

/** The lists and who is on them as they began, without whatever a case has made. */
/** Every list as it was. An id of 25 is of a list that a request made, whatever its name; other domains' ids are longer. */
async function reset(world: World) {
  const { db, ids } = world;
  const mine = lists(world);
  await db.query(
    "delete from custom_feed where \"ownerId\" = any($1) and kind in ('list', 'feed') and (id = any($2) or id ~ '^c[0-9a-z]{24}$')",
    [
      [...Object.values(ids), id(world, "blocker")],
      mine.map((list) => list.id),
    ],
  );
  await insert(db, "custom_feed", mine);
  await insert(db, "custom_feed_member", memberships(world));
  await insert(db, "custom_feed_leave", [
    { feedId: id(world, "private"), userId: id(world, "left") },
  ]);
}

const listRows = (world: World) => [
  {
    text: `select "ownerId", kind, name, description, visibility::text, pinned, tags, keywords, types, "updatedAt"
      from custom_feed where "ownerId" = any($1) order by name, "ownerId", id`,
    values: [Object.values(world.ids)],
  },
];
const memberRows = (world: World) => [
  {
    text: 'select "feedId", "userId" from custom_feed_member where "feedId" like $1 order by 1, 2',
    values: [`${world.ids.member}-l-%`],
  },
  {
    text: 'select "feedId", "userId" from custom_feed_leave where "feedId" like $1 order by 1, 2',
    values: [`${world.ids.member}-l-%`],
  },
];

const every = (world: World, more: string[] = []) =>
  ["private", "unlisted", "theirs", "shared", "published", "blocker", "feed"]
    .concat(more, "nothing")
    .map((name) => `/api/lists/${id(world, name)}`);

export const listsDomain: Domain = {
  name: "lists",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(db, [
      { id: at("a"), name: "A 'one'", handle: `${at("a")}h`.toLowerCase() },
      { id: at("b"), name: null },
      { id: at("new"), name: "New" },
      { id: at("left"), name: "Left" },
      { id: at("gone"), name: "Gone", banReason: "account_deleted" },
      { id: at("barred"), name: "Barred", bannedUntil: ago(-1, "day") },
      { id: at("leaving"), name: "Leaving", deletionScheduledAt: ago(0) },
      { id: at("blocker"), name: "Blocker" },
      { id: at("blocked"), name: "Blocked" },
      { id: at("blocks"), name: "Blocks" },
    ]);
    await insert(db, "user_profile", [
      {
        id: at("a"),
        userId: at("a"),
        displayName: "Ay",
        customImage: "/a.png",
        updatedAt: new Date(),
      },
    ]);
    await insert(db, "user_block", [
      { id: at("k1"), blockerId: ids.member, blockedId: at("blocked") },
      { id: at("k2"), blockerId: at("blocks"), blockedId: ids.member },
      { id: at("k3"), blockerId: at("blocker"), blockedId: ids.other },
    ]);
    const post = (
      name: string,
      userId: string,
      age: number,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId,
      content: `${name} "text" é`,
      createdAt: ago(age, "minute"),
      updatedAt: new Date(),
      ...more,
    });
    const tied = ago(30, "minute");
    await insert(db, "rmheet", [
      ...Array.from({ length: 34 }, (_, i) => post(`p${i}`, at("a"), 40 + i)),
      post("t1", at("a"), 0, { createdAt: tied }),
      post("t2", at("b"), 0, { createdAt: tied }),
      post("followers", at("a"), 2, { audience: "FOLLOWERS" }),
      post("secret", at("a"), 3, { audience: "PRIVATE" }),
      post("priced", at("a"), 4, { unlockPrice: 5 }),
      post("warned", at("a"), 5, { contentWarning: "  spoilers " }),
      post("deleted", at("a"), 6, { deletedAt: new Date() }),
      post("reply", at("a"), 7, { threadRootId: at("p0") }),
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/lists",
      paths: (world) => [
        "/api/lists",
        `/api/lists?member=${id(world, "a")}`,
        `/api/lists?member=${world.ids.other}&member=x`,
        "/api/lists?member=nobody",
        "/api/lists?member=",
      ],
      before: reset,
    },
    {
      endpoint: "POST /api/lists",
      paths: ["/api/lists"],
      bodies: [
        { name: "New one" },
        { name: "  New padded  ", bio: " b ", visibility: "UNLISTED" },
        { name: "New", bio: "" },
        { name: "New", bio: null },
        { name: "New", visibility: "PUBLIC" },
        { name: "   " },
        { name: "x".repeat(51) },
        { name: "New", bio: "x".repeat(201) },
        { name: 1 },
        {},
        [],
        "{",
      ],
      before: reset,
      rows: listRows,
    },
    {
      endpoint: "GET /api/lists/$id",
      paths: (world) => every(world, ["empty"]),
      before: reset,
    },
    {
      endpoint: "PATCH /api/lists/$id",
      paths: (world) =>
        ["private", "theirs", "feed", "full0", "full7", "nothing"].map(
          (name) => `/api/lists/${id(world, name)}`,
        ),
      bodies: [
        { name: " New name " },
        {},
        { other: 1 },
        { bio: null },
        { bio: "  " },
        { visibility: "UNLISTED" },
        { pinned: true },
        { pinned: false },
        { visibility: "PUBLIC" },
        { name: "" },
        { pinned: "yes" },
        { name: null },
        [],
      ],
      before: reset,
      rows: listRows,
    },
    {
      endpoint: "DELETE /api/lists/$id",
      paths: (world) =>
        ["private", "theirs", "feed", "nothing"].map(
          (name) => `/api/lists/${id(world, name)}`,
        ),
      before: reset,
      rows: (world) => [...listRows(world), ...memberRows(world)],
    },
    {
      endpoint: "GET /api/lists/on",
      paths: (world) => [
        "/api/lists/on",
        `/api/lists/on?cursor=${encodeURIComponent(`${ago(7, "hour").toISOString()}|${id(world, "shared")}`)}`,
        "/api/lists/on?cursor=",
        "/api/lists/on?cursor=x",
        "/api/lists/on?cursor=%7Cx",
        `/api/lists/on?cursor=${"x".repeat(101)}`,
      ],
      nodes: () => ["/api/lists/on?cursor=soon%7Cx"],
      before: reset,
    },
    {
      endpoint: "GET /api/lists/$id/feed",
      paths: (world) => {
        const at = (name: string) => `/api/lists/${id(world, name)}/feed`;
        const cursor = encodeURIComponent(
          `${ago(45, "minute").toISOString()}|${id(world, "p5")}`,
        );
        return [
          ...every(world, ["empty"]).map((path) => `${path}/feed`),
          `${at("private")}?cursor=${cursor}`,
          `${at("private")}?cursor=x`,
          `${at("private")}?cursor=`,
        ];
      },
      nodes: (world) => [
        `/api/lists/${id(world, "shared")}/feed?cursor=soon%7Cx`,
      ],
      before: reset,
    },
    {
      endpoint: "POST /api/lists/$id/leave",
      paths: (world) =>
        ["theirs", "shared", "published", "blocker", "feed", "nothing"].map(
          (name) => `/api/lists/${id(world, name)}/leave`,
        ),
      together: true,
      before: reset,
      rows: memberRows,
    },
    {
      endpoint: "PUT /api/lists/$id/members",
      paths: (world) =>
        ["private", "theirs", "feed", "nothing"].map(
          (name) => `/api/lists/${id(world, name)}/members`,
        ),
      bodies: (world) => [
        ...[
          "new",
          "a",
          "left",
          "gone",
          "barred",
          "leaving",
          "blocked",
          "blocks",
        ].map((name) => ({ userId: id(world, name) })),
        { userId: world.ids.member },
        { userId: "deleted-user" },
        { userId: "nobody" },
        { userId: "" },
        { userId: "x".repeat(65) },
        {},
      ],
      together: true,
      before: reset,
      rows: memberRows,
    },
    {
      endpoint: "DELETE /api/lists/$id/members",
      paths: (world) =>
        ["private", "shared", "feed", "nothing"].map(
          (name) => `/api/lists/${id(world, name)}/members`,
        ),
      bodies: (world) => [
        { userId: id(world, "a") },
        { userId: world.ids.member },
        { userId: world.ids.other },
        { userId: "nobody" },
        { userId: "" },
        {},
      ],
      before: reset,
      rows: memberRows,
    },
  ],
};
