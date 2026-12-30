import type { Domain, World } from "./cases";
import { ago, put } from "./put";

const at = ({ ids }: World, name: string) => `${ids.member}-ep-${name}`;
/** A slug of this run: lower case, at most 48. */
const slug = ({ ids }: World, name: string) =>
  `ep-${ids.member
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "")
    .slice(-20)}-${name}`;

const NAMES = ["mine", "theirs", "private", "pending", "removed", "my-removed"];

/** The packs, items, uploads and installs of this run, as they were before a write. */
async function restore(world: World) {
  const { db, ids } = world;
  const mine = `${ids.member}-ep-%`;
  await db.query(
    `delete from emoji_pack where id like $1 or name like 'Made %'`,
    [mine],
  );
  await db.query(`delete from "Media" where id like $1`, [mine]);
  const pack = (name: string, ownerId: string, more = {}) => ({
    id: at(world, name),
    slug: slug(world, name),
    ownerId,
    name: `Pack ${name} é`,
    status: "APPROVED",
    createdAt: ago(2, name.length),
    updatedAt: ago(1),
    ...more,
  });
  await put(world, "emoji_pack", [
    pack("mine", ids.member, { itemCount: 2, subscriberCount: 1 }),
    pack("theirs", ids.other, {
      itemCount: 1,
      subscriberCount: 3,
      description: "100% é",
      coverUrl: "/c.png",
      kind: "mixed",
    }),
    pack("private", ids.other, { visibility: "private", itemCount: 1 }),
    pack("pending", ids.other, { status: "PENDING", itemCount: 1 }),
    pack("removed", ids.other, { status: "REMOVED", itemCount: 1 }),
    pack("my-removed", ids.member, { status: "REMOVED" }),
  ]);
  const item = (name: string, packName: string, position: number) => ({
    id: at(world, name),
    packId: at(world, packName),
    name,
    url: `/${name}.png`,
    alt: name,
    position,
  });
  await put(world, "emoji_pack_item", [
    item("two", "mine", 1),
    item("one", "mine", 0),
    item("fire", "theirs", 0),
  ]);
  await put(
    world,
    "emoji_pack_subscription",
    ["theirs", "removed", "pending"].map((name, position) => ({
      packId: at(world, name),
      userId: ids.member,
      position,
    })),
  );
  const media = (name: string, more = {}) => ({
    id: at(world, name),
    userId: ids.member,
    key: name,
    url: `/m/${name}.gif`,
    contentType: "image/gif",
    bytes: 1,
    createdAt: ago(0, 5),
    ...more,
  });
  await put(world, "Media", [
    media("free"),
    media("used", { status: "ATTACHED" }),
    media("old", { createdAt: ago(2) }),
    media("theirs-upload", { userId: ids.other }),
  ]);
}

const write = {
  before: restore,
  rows: (world: World) => {
    const mine = `${world.ids.member}-ep-%`;
    return [
      {
        text: `select "ownerId", slug, name, description, kind, visibility, status, "itemCount", "subscriberCount",
               "updatedAt" from emoji_pack where id like $1 or name like 'Made %' order by slug, "ownerId"`,
        values: [mine],
      },
      {
        text: `select "packId", name, kind, url, alt, animated, position, "usageCount" from emoji_pack_item
               where "packId" like $1 order by 1, 2`,
        values: [mine],
      },
      {
        text: `select "packId", "userId", position from emoji_pack_subscription where "packId" like $1 order by 1, 2`,
        values: [mine],
      },
      {
        text: `select id, status::text from "Media" where id like $1 order by id`,
        values: [mine],
      },
    ];
  },
};

const each = (world: World, tail = "") =>
  [...NAMES, "none"].map(
    (name) => `/api/emoji-packs/${slug(world, name)}${tail}`,
  );

export const emoji: Domain = {
  name: "emoji",
  async seed(world) {
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/emoji-packs",
      paths: (world) => [
        "/api/emoji-packs",
        "/api/emoji-packs?q=pack",
        "/api/emoji-packs?q=100%25",
        "/api/emoji-packs?q=%20",
        "/api/emoji-packs?q=nothing-at-all",
        `/api/emoji-packs?cursor=${at(world, "theirs")}`,
        `/api/emoji-packs?cursor=${at(world, "private")}`,
        "/api/emoji-packs?cursor=none",
        `/api/emoji-packs?q=${"x".repeat(61)}`,
        `/api/emoji-packs?cursor=${"x".repeat(65)}`,
      ],
    },
    {
      endpoint: "GET /api/emoji-packs/installed",
      paths: ["/api/emoji-packs/installed"],
    },
    { endpoint: "GET /api/emoji-packs/$slug", paths: (world) => each(world) },
    {
      endpoint: "POST /api/emoji-packs",
      ...write,
      paths: ["/api/emoji-packs"],
      bodies: [
        { name: "Made one" },
        { name: "  Made Ünïcode ½ ", description: "", kind: "sticker" },
        { name: "Made two", visibility: "private", description: " d " },
        { name: "" },
        { name: "x".repeat(61) },
        { name: "Made", kind: "gif" },
        { name: "Made", description: null },
        {},
      ],
    },
    {
      endpoint: "POST /api/emoji-packs/$slug/items",
      ...write,
      paths: (world) => each(world, "/items"),
      bodies: (world) => [
        { name: " Wave ", mediaId: at(world, "free"), alt: " a wave " },
        { name: "one", mediaId: at(world, "free"), alt: "a" },
        { name: "new", mediaId: at(world, "used"), alt: "a" },
        { name: "new", mediaId: at(world, "old"), alt: "a" },
        { name: "new", mediaId: at(world, "theirs-upload"), alt: "a" },
        { name: "new", mediaId: "none", alt: "a" },
        { name: "x", mediaId: at(world, "free"), alt: "a" },
        { name: "new", mediaId: at(world, "free"), alt: " " },
        {},
      ],
    },
    {
      endpoint: "DELETE /api/emoji-packs/$slug/items",
      ...write,
      paths: (world) => each(world, "/items"),
      bodies: (world) => [
        { itemId: at(world, "one") },
        { itemId: at(world, "fire") },
        { itemId: "none" },
        {},
      ],
    },
    {
      endpoint: "POST /api/emoji-packs/$slug/subscribe",
      ...write,
      paths: (world) => each(world, "/subscribe"),
    },
    {
      endpoint: "DELETE /api/emoji-packs/$slug/subscribe",
      ...write,
      paths: (world) => each(world, "/subscribe"),
    },
  ],
};
