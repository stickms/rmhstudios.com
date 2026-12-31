import type { Case, Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;
const owners = (world: World) => Object.values(world.ids);

async function restore(world: World) {
  const { member, other } = world.ids;
  await world.db.query(
    `delete from custom_feed where "ownerId" = any($1) and (name like 'made %' or id like $2)`,
    [owners(world), `${member}-fw%`],
  );
  const updatedAt = ago(1, "day");
  const feed = (
    id: string,
    ownerId: string,
    extra: Record<string, unknown> = {},
  ) => ({
    id: at(world, id),
    ownerId,
    name: `made ${id}`,
    tags: ["x"],
    keywords: [],
    createdAt: ago(9, "day"),
    updatedAt,
    ...extra,
  });
  await put(world.db, "custom_feed", [
    feed("fw1", member),
    feed("fw2", other, {
      isPublic: true,
      visibility: "PUBLIC",
      subscriberCount: 1,
    }),
    feed("fw3", other),
    feed("fw4", other, { isPublic: true, visibility: "PUBLIC" }),
  ]);
  await put(world.db, "custom_feed_subscription", [
    { feedId: at(world, "fw2"), userId: member },
  ]);
}

const rows: Case["rows"] = (world) => [
  {
    text: `select "ownerId", kind, name, description, tags, keywords, "isPublic", visibility::text, "subscriberCount"
      from custom_feed where "ownerId" = any($1) and (name like 'made %' or id like $2) order by name, "ownerId"`,
    values: [owners(world), `${world.ids.member}-fw%`],
  },
  {
    text: `select f.name, m."userId" from custom_feed_member m join custom_feed f on f.id = m."feedId"
      where f."ownerId" = any($1) and f.name like 'made %' order by 1, 2`,
    values: [owners(world)],
  },
  {
    text: `select f.name, s."userId" from custom_feed_subscription s join custom_feed f on f.id = s."feedId"
      where f."ownerId" = any($1) and f.name like 'made %' order by 1, 2`,
    values: [owners(world)],
  },
];

export const feeds: Domain = {
  name: "feeds",
  async seed(world) {
    const { member, other, admin } = world.ids;
    const id = (name: string) => `${member}-${name}`;
    const handle = `feeder_${member.slice(0, 8).toLowerCase()}`;
    const updatedAt = new Date();
    await people(world.db, [
      {
        id: id("feeder"),
        name: "Feeder",
        handle,
        email: `${id("feeder")}@x.test`,
      },
    ]);
    const feed = (name: string, extra: Record<string, unknown>) => ({
      id: id(name),
      ownerId: member,
      name: `Feed ${name} 👍`,
      createdAt: ago(3, "day"),
      updatedAt,
      ...extra,
    });
    await put(world.db, "custom_feed", [
      feed("f-people", { description: "About", createdAt: ago(5, "day") }),
      feed("f-tags", {
        tags: [`tag_${member.slice(0, 6).toLowerCase()}`],
        isPublic: true,
        visibility: "PUBLIC",
        subscriberCount: 3,
      }),
      feed("f-words", {
        keywords: ["kumquat", "50%"],
        visibility: "UNLISTED",
        ownerId: other,
      }),
      feed("f-private", { ownerId: other, tags: ["x"] }),
      feed("f-popular", {
        ownerId: admin,
        isPublic: true,
        visibility: "PUBLIC",
        subscriberCount: 9,
      }),
      feed("f-empty", {}),
      feed("f-search", { kind: "search", query: "q", types: ["posts"] }),
    ]);
    await put(world.db, "custom_feed_member", [
      { feedId: id("f-people"), userId: id("feeder") },
      { feedId: id("f-people"), userId: other },
      { feedId: id("f-words"), userId: id("feeder") },
    ]);
    await put(world.db, "custom_feed_subscription", [
      { feedId: id("f-popular"), userId: member, createdAt: ago(1, "day") },
      { feedId: id("f-tags"), userId: other, createdAt: ago(1, "day") },
    ]);
    const posts: Record<string, unknown>[] = [
      { content: "a kumquat" },
      { content: "A KUMQUAT paid", unlockPrice: 5 },
      { content: "kumquat followers", audience: "FOLLOWERS" },
      { content: "50 percent" },
      { content: "kumquat old", createdAt: ago(20, "day") },
      { content: "kumquat deleted", deletedAt: updatedAt },
      ...Array.from({ length: 24 }, (_, n) => ({
        userId: id("feeder"),
        content: `Paged ${n}`,
        createdAt: ago(30 + (n >> 1), "minute"),
      })),
    ];
    await put(
      world.db,
      "rmheet",
      posts.map((post, n) => ({
        id: id(`fp${String(n).padStart(2, "0")}`),
        userId: other,
        createdAt: ago(10, "minute"),
        updatedAt,
        ...post,
      })),
    );
    await put(world.db, "hashtag", [
      {
        id: id("fh"),
        tag: `tag_${member.slice(0, 6).toLowerCase()}`,
        updatedAt,
      },
    ]);
    await put(
      world.db,
      "post_hashtag",
      [0, 3, 4].map((n) => ({
        id: id(`fph${n}`),
        hashtagId: id("fh"),
        rmheetId: id(`fp0${n}`),
      })),
    );
    return { feeds: handle };
  },
  cases: [
    { endpoint: "GET /api/feeds", paths: ["/api/feeds"] },
    {
      endpoint: "GET /api/feeds/$id",
      paths: (world) => [
        ...[
          "f-people",
          "f-tags",
          "f-words",
          "f-private",
          "f-empty",
          "f-search",
          "nothing",
        ].map((n) => `/api/feeds/${at(world, n)}`),
        `/api/feeds/${at(world, "f-people")}?cursor=nonsense`,
        `/api/feeds/${at(world, "f-people")}?cursor=${new Date(Date.now() - 35 * 60_000).toISOString()}%7Cz`,
        `/api/feeds/${at(world, "f-people")}?cursor=${"x".repeat(81)}`,
      ],
      anyOrder: ["people"],
    },
    {
      endpoint: "POST /api/feeds",
      paths: ["/api/feeds"],
      bodies: (world) => [
        {
          name: " made a ",
          tags: ["#Café_1", "café_1", "B"],
          keywords: [" Word ", "word"],
          isPublic: true,
        },
        {
          name: "made b",
          description: "",
          people: [
            `@${world.seeded.feeds!.toUpperCase()}`,
            world.ids.other,
            "nobody",
          ],
        },
        { name: "made c", people: ["nobody"] },
        { name: "made d" },
        { name: "made e", tags: ["a b"] },
        { name: "made f", tags: ["a", "b", "c", "d", "e", "f"] },
        { name: "made g", keywords: ["x"] },
        { name: "made h", tags: null },
        { name: "m" },
        {},
      ],
      before: restore,
      rows,
      unstable: ["id"],
    },
    {
      endpoint: "PATCH /api/feeds/$id",
      paths: (world) =>
        ["fw1", "fw2", "nothing"].map((n) => `/api/feeds/${at(world, n)}`),
      bodies: (world) => [
        {
          name: "made renamed",
          people: [world.ids.other],
          isPublic: true,
          description: "d",
        },
        { name: "made renamed", keywords: ["kk"] },
        { name: "made renamed" },
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "DELETE /api/feeds/$id",
      paths: (world) =>
        ["fw1", "fw2", "nothing"].map((n) => `/api/feeds/${at(world, n)}`),
      before: restore,
      rows,
    },
    {
      endpoint: "POST /api/feeds/$id/subscribe",
      paths: (world) =>
        ["fw1", "fw2", "fw3", "fw4", "nothing"].map(
          (n) => `/api/feeds/${at(world, n)}/subscribe`,
        ),
      bodies: [{}],
      before: restore,
      rows,
    },
    {
      endpoint: "DELETE /api/feeds/$id/subscribe",
      paths: (world) =>
        ["fw2", "fw3", "fw4"].map(
          (n) => `/api/feeds/${at(world, n)}/subscribe`,
        ),
      before: restore,
      rows,
    },
  ],
};
