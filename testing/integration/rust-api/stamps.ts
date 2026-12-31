import type { Case, Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;

async function restore(world: World) {
  const { member, other } = world.ids;
  await world.db.query(`update stamp set "addCount" = 5 where id = $1`, [
    at(world, "s00"),
  ]);
  await put(world.db, "profile_stamp", [
    { userId: member, stampId: at(world, "s00"), createdAt: ago(1, "day") },
    { userId: other, stampId: at(world, "s00"), createdAt: ago(1, "day") },
  ]);
}

const rows: Case["rows"] = (world) => [
  {
    text: `select id, "addCount" from stamp where id like $1 order by 1`,
    values: [`${world.ids.member}-%`],
  },
  {
    text: `select "userId", "stampId" from profile_stamp where "stampId" like $1 order by 1, 2`,
    values: [`${world.ids.member}-%`],
  },
];

export const stamps: Domain = {
  name: "stamps",
  async seed(world) {
    const { member, other } = world.ids;
    const id = (name: string) => `${member}-${name}`;
    await people(world.db, [
      { id: id("stamper"), name: "Stamper", email: `${id("stamper")}@x.test` },
    ]);
    await put(
      world.db,
      "stamp",
      Array.from({ length: 46 }, (_, n) => ({
        id: id(`s${String(n).padStart(2, "0")}`),
        creatorId: n % 2 ? other : n < 8 ? member : id("stamper"),
        name: `Stamp "${n}" 👍`,
        imageKey: `k${n}`,
        imageUrl: `/api/stamps/image/k${n}.webp`,
        width: 88,
        height: 31,
        bytes: 100,
        addCount: n % 5,
        createdAt: ago(10 + (n >> 1), "minute"),
        ...(n === 3 ? { removedAt: new Date() } : {}),
      })),
    );
    await put(
      world.db,
      "profile_stamp",
      [1, 2, 3, 4].map((n) => ({
        userId: member,
        stampId: id(`s0${n}`),
        createdAt: ago(n >> 1, "hour"),
      })),
    );
    return { stamps: member };
  },
  cases: [
    {
      endpoint: "GET /api/stamps",
      paths: (world) => [
        "/api/stamps",
        "/api/stamps?sort=popular",
        "/api/stamps?sort=old",
        `/api/stamps?cursor=${at(world, "s38")}`,
        `/api/stamps?sort=popular&cursor=${at(world, "s14")}`,
        `/api/stamps?cursor=${at(world, "s03")}`,
        "/api/stamps?cursor=nothing",
        "/api/stamps?cursor=",
        `/api/stamps?cursor=${"x".repeat(65)}`,
      ],
    },
    { endpoint: "GET /api/stamps/mine", paths: ["/api/stamps/mine"] },
    {
      endpoint: "GET /api/profile/$id/stamps",
      paths: (world) => [
        `/api/profile/${world.ids.member}/stamps`,
        "/api/profile/nobody/stamps",
      ],
    },
    {
      endpoint: "DELETE /api/stamps/$id/wall",
      paths: (world) =>
        ["s00", "s40", "nothing"].map(
          (n) => `/api/stamps/${at(world, n)}/wall`,
        ),
      before: restore,
      rows,
    },
  ],
};
