import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-fd-${name}`;
/** A tag of this domain's own. */
const tag = ({ ids }: World) =>
  `fd${ids.member
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "")
    .slice(0, 20)}`;

const feed = (
  world: World,
  name: string,
  ownerId: string,
  more: Record<string, unknown> = {},
) => ({
  id: id(world, name),
  ownerId,
  name: `Feed "${name}" é`,
  tags: [],
  keywords: [],
  createdAt: new Date("2026-02-01"),
  updatedAt: new Date("2026-02-01"),
  ...more,
});

/** The feeds a write may have changed, as they were; what a write made is dropped. */
async function reset(world: World) {
  const { db, ids } = world;
  const like = `${id(world, "")}%`;
  await db.query(
    'delete from custom_feed where "ownerId" = any($1) and id not like $2',
    [Object.values(ids), like],
  );
  await db.query("delete from custom_feed where id = any($1)", [
    ["edit", "public"].map((name) => id(world, name)),
  ]);
  await put(db, "custom_feed", [
    feed(world, "edit", ids.member, { tags: [tag(world)] }),
    feed(world, "public", ids.other, {
      tags: [tag(world)],
      isPublic: true,
      visibility: "PUBLIC",
      subscriberCount: 1,
    }),
  ]);
  await put(db, "custom_feed_subscription", [
    { feedId: id(world, "public"), userId: ids.admin },
  ]);
}

const rows = (world: World) => [
  {
    text: `select name, description, tags, keywords, "isPublic", visibility::text, "subscriberCount", kind, "ownerId"
      from custom_feed where "ownerId" = any($1) order by name, "ownerId"`,
    values: [Object.values(world.ids)],
  },
  {
    text: `select f.name, m."userId" from custom_feed_member m join custom_feed f on f.id = m."feedId"
      where f."ownerId" = any($1) order by 1, 2`,
    values: [Object.values(world.ids)],
  },
  {
    text: `select "feedId", "userId" from custom_feed_subscription where "userId" = any($1) and "feedId" like $2 order by 1, 2`,
    values: [Object.values(world.ids), `${id(world, "")}%`],
  },
];

const paths =
  (end: string, ...names: string[]) =>
  (world: World) =>
    [...names, "nothing"].map((name) => `/api/feeds/${id(world, name)}${end}`);

const bodies = (world: World) => [
  { name: "  By tag  ", tags: [` #${tag(world).toUpperCase()} `, tag(world)] },
  {
    name: "By people",
    description: "",
    people: [`@${id(world, "author")}H`, world.ids.admin, "nobody-at-all"],
    keywords: ["  Zebra ", "zebra"],
    isPublic: true,
  },
  { name: "Nobody", people: ["nobody-at-all"] },
  { name: "Nothing" },
  { name: "x", tags: ["a"] },
  { name: "Bad tag", tags: ["a b"] },
  { name: "Sign", tags: ["##a"] },
  { name: "Many", tags: ["a", "b", "c", "d", "e", "f"] },
  { name: "Short word", keywords: ["a"] },
  { name: "Null", tags: null },
  { name: "Text", isPublic: "yes", tags: ["a"] },
  {},
];

export const feeds: Domain = {
  name: "feeds",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(db, [
      { id: at("author"), name: "Author é", handle: `${at("author")}h` },
      { id: at("plain"), name: "Plain" },
    ]);
    const post = (
      name: string,
      userId: string,
      minutes: number,
      content: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId,
      content,
      createdAt: ago(minutes, "minute"),
      updatedAt: new Date(),
      ...more,
    });
    const moment = ago(30, "minute");
    await put(db, "rmheet", [
      // More than a page, two of one moment.
      ...Array.from({ length: 24 }, (_, i) =>
        post(`p${i}`, at("author"), i + 1, `Number ${i} 🎉`),
      ),
      post("same1", at("author"), 0, "one", { createdAt: moment }),
      post("same2", at("author"), 0, "two", { createdAt: moment }),
      post("tagged", at("plain"), 3, "Tagged"),
      post("said", at("plain"), 4, "A ZEBRA crossing"),
      post("priced", at("plain"), 5, "zebra behind a price", {
        unlockPrice: 5,
      }),
      post("secret", at("author"), 1, "private zebra", { audience: "PRIVATE" }),
      post("gone", at("author"), 1, "deleted zebra", { deletedAt: new Date() }),
    ]);
    await put(db, "hashtag", [
      { id: at("tag"), tag: tag(world), updatedAt: new Date() },
    ]);
    await put(db, "post_hashtag", [
      { id: at("h1"), rmheetId: at("tagged"), hashtagId: at("tag") },
      { id: at("h2"), rmheetId: at("secret"), hashtagId: at("tag") },
    ]);
    await put(db, "custom_feed", [
      feed(world, "mixed", ids.member, {
        tags: [tag(world)],
        keywords: ["zebra"],
        description: "All three",
      }),
      feed(world, "empty", ids.member),
      feed(world, "linked", ids.other, {
        keywords: ["zebra"],
        visibility: "UNLISTED",
      }),
      feed(world, "private", ids.other, { keywords: ["zebra"] }),
      feed(world, "alert", ids.member, { kind: "alert", query: "zebra" }),
    ]);
    await put(db, "custom_feed_member", [
      { feedId: at("mixed"), userId: at("author") },
    ]);
    await reset(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/feeds", paths: ["/api/feeds"] },
    {
      endpoint: "GET /api/feeds/$id",
      paths: (world) => {
        const mixed = `/api/feeds/${id(world, "mixed")}`;
        const cursor = (text: string) =>
          `${mixed}?cursor=${encodeURIComponent(text)}`;
        return [
          ...paths("", "mixed", "empty", "linked", "private")(world),
          cursor(`${ago(10, "minute").toISOString()}|${id(world, "p9")}`),
          cursor("2020-01-01T00:00:00.000Z|x"),
          cursor("|x"),
          cursor("x"),
          cursor("x".repeat(81)),
        ];
      },
      nodes: (world) => [`/api/feeds/${id(world, "alert")}`],
      // Node reads the owner's people in no order.
      anyOrder: ["people"],
    },
    {
      endpoint: "POST /api/feeds",
      paths: ["/api/feeds"],
      bodies,
      before: reset,
      rows,
    },
    {
      endpoint: "PATCH /api/feeds/$id",
      paths: paths("", "edit", "public", "alert"),
      bodies,
      before: reset,
      rows,
    },
    {
      endpoint: "DELETE /api/feeds/$id",
      paths: paths("", "edit", "public"),
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/feeds/$id/subscribe",
      atOnce: true,
      paths: paths("/subscribe", "public", "edit", "linked"),
      before: reset,
      rows,
    },
    {
      endpoint: "DELETE /api/feeds/$id/subscribe",
      paths: paths("/subscribe", "public", "edit"),
      before: reset,
      rows,
    },
  ],
};
