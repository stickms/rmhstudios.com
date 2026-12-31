import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-w-${name}`;
const slug = ({ ids }: World, name: string) =>
  `wr-${ids.member
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "")
    .slice(0, 20)}-${name}`;

/** Put back what a write of these cases may have changed. */
async function reset(world: World) {
  const { db, ids } = world;
  const readers = Object.values(ids);
  await db.query(
    `delete from webring where "ownerId" = any($1) and id not like $2`,
    [readers, `${id(world, "")}%`],
  );
  await db.query(
    `delete from webring_member where "userId" = any($1) and "ringId" like $2 and "ringId" <> $3`,
    [readers, `${id(world, "")}%`, id(world, "mine")],
  );
  await put(db, "webring", [
    ring(world, "mine", ids.member),
    ring(world, "closing", ids.other),
  ]);
  await put(db, "webring_member", [
    { ringId: id(world, "mine"), userId: ids.member, joinedAt: ago(5) },
    { ringId: id(world, "closing"), userId: ids.other, joinedAt: ago(4) },
  ]);
  await db.query(
    `update webring r set "memberCount" = (select count(*) from webring_member m where m."ringId" = r.id) where r.id like $1`,
    [`${id(world, "")}%`],
  );
  await db.query('delete from profile_layout where "userId" = any($1)', [
    readers,
  ]);
  await db.query(
    `insert into profile_layout ("userId", modules, "updatedAt") values ($1, $2, now())`,
    [
      ids.other,
      JSON.stringify([
        { kind: "about", config: { text: "hi", more: 1 } },
        { kind: "nothing" },
        { kind: "made" },
      ]),
    ],
  );
}

const ring = (
  world: World,
  name: string,
  ownerId: string,
  more: Record<string, unknown> = {},
) => ({
  id: id(world, name),
  slug: slug(world, name),
  name: `Ring "${name}" é`,
  ownerId,
  memberCount: 1,
  createdAt: new Date("2026-01-01"),
  ...more,
});

const rows = (world: World) => {
  const readers = [Object.values(world.ids)];
  return [
    {
      text: `select name, description, "ownerId", "memberCount" from webring where "ownerId" = any($1) order by name, "ownerId"`,
      values: readers,
    },
    {
      text: `select r.name, m."userId" from webring_member m join webring r on r.id = m."ringId" where m."userId" = any($1) order by 1, 2`,
      values: readers,
    },
    {
      text: `select "userId", modules from profile_layout where "userId" = any($1) order by 1`,
      values: readers,
    },
  ];
};

const paths =
  (names: string[], end = "") =>
  (world: World) => [
    ...names.map((name) => `/api/webrings/${slug(world, name)}${end}`),
    `/api/webrings/nothing${end}`,
    `/api/webrings/No%20Such${end}`,
  ];

export const webrings: Domain = {
  name: "webrings",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(db, [
      { id: at("plain"), name: "Plain é", handle: `${at("plain")}h` },
      { id: at("gone"), name: "Gone", banReason: "account_deleted" },
      { id: at("out"), name: "Out", bannedUntil: ago(-3, "day") },
      {
        id: at("leaving"),
        name: "Leaving",
        deletionScheduledAt: ago(-3, "day"),
      },
      { id: at("blocker"), name: "Blocker" },
      { id: at("filler"), name: "Filler" },
    ]);
    await put(db, "user_block", [
      { id: at("block"), blockerId: at("blocker"), blockedId: ids.other },
    ]);
    await put(db, "webring", [
      ring(world, "crowd", at("plain"), {
        description: "Many",
        memberCount: 6,
      }),
      ring(world, "full", at("filler"), { memberCount: 500 }),
      ring(world, "removed", at("plain"), { removedAt: new Date() }),
      ring(world, "pair", at("plain"), { memberCount: 2 }),
    ]);
    await put(db, "webring_member", [
      ...["plain", "gone", "out", "leaving", "blocker", "filler"].map(
        (name, i) => ({
          ringId: at("crowd"),
          userId: at(name),
          joinedAt: ago(10 - (i >> 1), "day"),
        }),
      ),
      { ringId: at("pair"), userId: at("plain"), joinedAt: ago(2, "day") },
      { ringId: at("pair"), userId: at("filler"), joinedAt: ago(1, "day") },
    ]);
    await reset(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/webrings", paths: ["/api/webrings"] },
    {
      endpoint: "GET /api/webrings/$slug",
      paths: paths(["crowd", "mine", "removed", "pair"]),
    },
    {
      endpoint: "GET /api/webrings/$slug/hop",
      // One member to land on: `pair` from its other one. More would be chance.
      paths: (world) => {
        const hop = `/api/webrings/${slug(world, "pair")}/hop`;
        return [
          `${hop}?from=${id(world, "plain")}`,
          `${hop}?from=${id(world, "filler")}`,
          `/api/webrings/${slug(world, "mine")}/hop?from=${world.ids.member}`,
          `/api/webrings/${slug(world, "removed")}/hop?from=x`,
          "/api/webrings/nothing/hop?from=x",
          "/api/webrings/No%20Such/hop?from=x",
          hop,
          `${hop}?from=`,
          `${hop}?from=${"x".repeat(65)}`,
        ];
      },
    },
    {
      endpoint: "POST /api/webrings",
      paths: ["/api/webrings"],
      bodies: [
        { name: "  Ünïcode -- Ring!  ", description: "  about  " },
        { name: "Zq ring", description: "   " },
        { name: "☃☃☃" },
        { name: "ab" },
        { name: "x".repeat(61) },
        { name: "Fine", description: "x".repeat(281) },
        { name: "Fine", description: null },
        {},
      ],
      before: reset,
      rows,
    },
    {
      endpoint: "DELETE /api/webrings/$slug",
      paths: paths(["mine", "closing", "removed"]),
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/webrings/$slug/membership",
      paths: paths(["crowd", "mine", "full", "removed"], "/membership"),
      before: reset,
      rows,
    },
    {
      endpoint: "DELETE /api/webrings/$slug/membership",
      paths: paths(["crowd", "mine", "closing"], "/membership"),
      before: reset,
      rows,
    },
  ],
};
