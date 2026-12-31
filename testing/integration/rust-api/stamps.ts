import type { Domain, World } from "./cases";
import { FORM, form, png } from "./forms";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-st-${name}`;

async function reset(world: World) {
  const { db, ids } = world;
  const like = `${id(world, "")}%`;
  await db.query(
    `delete from stamp where "creatorId" = any($1) and (name like 'Made%' or name = 'Doomed')`,
    [Object.values(ids)],
  );
  await put(db, "stamp", [
    {
      id: id(world, "doomed"),
      creatorId: ids.member,
      name: "Doomed",
      imageKey: "profile-stamps/doomed.webp",
      imageUrl: "/api/stamps/image/doomed.webp",
      width: 88,
      height: 31,
      bytes: 1,
      createdAt: ago(9, "day"),
    },
  ]);
  await db.query('delete from profile_stamp where "userId" = any($1)', [
    Object.values(ids),
  ]);
  await put(db, "profile_stamp", [
    { userId: ids.member, stampId: id(world, "s1"), createdAt: ago(2, "day") },
    { userId: ids.other, stampId: id(world, "s2"), createdAt: ago(1, "day") },
  ]);
  await db.query(
    `update stamp s set "addCount" = (select count(*) from profile_stamp p where p."stampId" = s.id) where s.id like $1`,
    [like],
  );
  await db.query('delete from profile_layout where "userId" = any($1)', [
    Object.values(ids),
  ]);
}

const rows = (world: World) => [
  {
    text: 'select "userId", "stampId" from profile_stamp where "userId" = any($1) order by 1, 2',
    values: [Object.values(world.ids)],
  },
  {
    text: 'select id, "addCount" from stamp where id like $1 order by id',
    values: [`${id(world, "")}%`],
  },
  {
    text: 'select "userId", modules from profile_layout where "userId" = any($1) order by 1',
    values: [Object.values(world.ids)],
  },
];

const wall = (world: World) =>
  ["s0", "s1", "s2", "removed", "blocked", "nothing"].map(
    (name) => `/api/stamps/${id(world, name)}/wall`,
  );

export const stamps: Domain = {
  name: "stamps",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(db, [
      { id: at("maker"), name: 'Maker "é"', handle: `${at("maker")}h` },
      { id: at("blocker"), name: "Blocker" },
    ]);
    await put(db, "user_block", [
      { id: at("block"), blockerId: at("blocker"), blockedId: ids.member },
    ]);
    const stamp = (
      name: string,
      creatorId: string,
      createdAt: Date,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      creatorId,
      name: `Stamp ${name} 🎉`,
      imageKey: `profile-stamps/${name}.webp`,
      imageUrl: `/api/stamps/image/${name}.webp`,
      width: 88,
      height: 31,
      bytes: 100,
      createdAt,
      ...more,
    });
    const moment = ago(3, "day");
    await put(db, "stamp", [
      // Enough for a second page, several of one moment.
      ...Array.from({ length: 45 }, (_, i) =>
        stamp(`s${i}`, at("maker"), i < 4 ? moment : ago(i + 4, "day")),
      ),
      stamp("own", ids.member, ago(1, "day")),
      stamp("removed", ids.member, ago(1, "day"), { removedAt: new Date() }),
      stamp("blocked", at("blocker"), ago(2, "day")),
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/stamps",
      paths: (world) => [
        "/api/stamps",
        "/api/stamps?sort=popular",
        `/api/stamps?cursor=${id(world, "s2")}`,
        `/api/stamps?cursor=${id(world, "removed")}`,
        `/api/stamps?sort=popular&cursor=${id(world, "s9")}`,
        "/api/stamps?cursor=nothing",
        "/api/stamps?cursor=",
        `/api/stamps?cursor=${"x".repeat(65)}`,
        "/api/stamps?sort=old",
      ],
    },
    { endpoint: "GET /api/stamps/mine", paths: ["/api/stamps/mine"] },
    {
      endpoint: "POST /api/stamps/$id/wall",
      atOnce: true,
      paths: wall,
      before: reset,
      rows,
    },
    {
      endpoint: "DELETE /api/stamps/$id/wall",
      paths: wall,
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/stamps",
      paths: ["/api/stamps"],
      headers: () => [FORM],
      bodies: [
        form({ image: png(88, 31), name: "  Made é  " }),
        form({ image: png(200, 31), name: "Made" }),
        form({ image: png(8, 8), name: "Made" }),
        form({ image: Buffer.from("no picture"), name: "Made" }),
        form({ image: Buffer.alloc(97 * 1024), name: "Made" }),
        form({ image: Buffer.alloc(200 * 1024), name: "Made" }),
        form({ image: png(88, 31), name: "x".repeat(41) }),
        form({ image: png(88, 31) }),
        form({ image: "text", name: "Made" }),
      ],
      before: reset,
      // The file's name holds the moment.
      unstable: ["imageUrl"],
      rows: (world) => [
        {
          text: 'select "creatorId", name, width, height from stamp where "creatorId" = any($1) and name like \'Made%\' order by 1, 2',
          values: [Object.values(world.ids)],
        },
      ],
    },
    {
      endpoint: "DELETE /api/stamps/$id",
      paths: (world) => [
        `/api/stamps/${id(world, "doomed")}`,
        `/api/stamps/${id(world, "s1")}`,
        "/api/stamps/nothing",
      ],
      before: reset,
      rows,
    },
    {
      endpoint: "GET /api/stamps/image/$filename",
      paths: [
        "/api/stamps/image/nothing.webp",
        "/api/stamps/image/nothing.png",
        "/api/stamps/image/..%2Fx.webp",
      ],
    },
  ],
};
