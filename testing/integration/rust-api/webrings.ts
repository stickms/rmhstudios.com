import type { Case, Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;
const slug = (world: World, name: string) =>
  `${world.ids.member}-${name}`.toLowerCase().replace(/[^a-z0-9-]/g, "-");

async function restore(world: World) {
  const { member, other } = world.ids;
  await world.db.query(`delete from webring where id = any($1)`, [
    [at(world, "mine"), at(world, "theirs")],
  ]);
  await put(world.db, "webring", [
    {
      id: at(world, "mine"),
      slug: slug(world, "mine"),
      name: "Mine",
      ownerId: member,
      memberCount: 1,
      createdAt: ago(1, "day"),
    },
    {
      id: at(world, "theirs"),
      slug: slug(world, "theirs"),
      name: "Theirs",
      ownerId: world.ids.admin,
      memberCount: 1,
      createdAt: ago(1, "day"),
    },
  ]);
  await put(world.db, "webring_member", [
    { ringId: at(world, "mine"), userId: other, joinedAt: ago(1, "day") },
  ]);
}

const rows: Case["rows"] = (world) => [
  {
    text: `select id from webring where id like $1 order by 1`,
    values: [`${world.ids.member}-%`],
  },
  {
    text: `select "ringId", "userId" from webring_member where "ringId" like $1 order by 1, 2`,
    values: [`${world.ids.member}-%`],
  },
];

export const webrings: Domain = {
  name: "webrings",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const id = (name: string) => `${member}-${name}`;
    const person = (name: string, extra = {}) => ({
      id: id(name),
      name: `${name} "👍"`,
      email: `${id(name)}@x.test`,
      handle: `${name}_${member.slice(0, 6).toLowerCase()}`,
      ...extra,
    });
    await people(world.db, [
      person("r-a"),
      person("r-gone", { banReason: "account_deleted" }),
      person("r-leaving", { deletionScheduledAt: ago(1, "day") }),
      person("r-blocker"),
      person("r-past", { bannedUntil: ago(1, "day"), banReason: "spam" }),
    ]);
    await put(world.db, "user_block", [
      { id: id("rblock"), blockerId: id("r-blocker"), blockedId: member },
    ]);
    const ring = (name: string, extra: Record<string, unknown>) => ({
      id: id(name),
      slug: slug(world, name),
      name: `Ring ${name} 👍`,
      ownerId: other,
      createdAt: ago(3, "day"),
      ...extra,
    });
    await put(world.db, "webring", [
      ring("full", {
        memberCount: 800,
        description: "A ring",
        ownerId: member,
      }),
      ring("second", { memberCount: 800, createdAt: ago(2, "day") }),
      ring("alone", { memberCount: 799 }),
      ring("empty", { memberCount: 0 }),
      ring("removed", { memberCount: 900, removedAt: new Date() }),
    ]);
    const join = (name: string, userId: string, minutes: number) => ({
      ringId: id(name),
      userId,
      joinedAt: ago(minutes, "minute"),
    });
    const everyone = [
      other,
      admin,
      banned,
      member,
      id("r-a"),
      id("r-gone"),
      id("r-leaving"),
      id("r-blocker"),
      id("r-past"),
    ];
    await put(world.db, "webring_member", [
      ...everyone.map((user, n) => join("full", user, 100 - n)),
      join("second", id("r-a"), 50),
      join("second", member, 40),
      join("alone", id("r-a"), 30),
      join("removed", id("r-a"), 20),
    ]);
    return { webrings: member };
  },
  cases: [
    { endpoint: "GET /api/webrings", paths: ["/api/webrings"], fresh: true },
    {
      endpoint: "GET /api/webrings/$slug",
      paths: (world) => [
        ...["full", "second", "alone", "empty", "removed", "nothing"].map(
          (n) => `/api/webrings/${slug(world, n)}`,
        ),
        "/api/webrings/Not%20a%20slug",
      ],
    },
    {
      endpoint: "GET /api/profile/$id/webrings",
      paths: (world) => [
        `/api/profile/${at(world, "r-a")}/webrings`,
        `/api/profile/${world.ids.member}/webrings`,
        `/api/profile/${at(world, "r-gone")}/webrings`,
        `/api/profile/${at(world, "r-blocker")}/webrings`,
        `/api/profile/${world.ids.other}/webrings`,
        "/api/profile/nobody/webrings",
      ],
    },
    {
      endpoint: "DELETE /api/webrings/$slug",
      paths: (world) =>
        ["mine", "theirs", "nothing"].map(
          (n) => `/api/webrings/${slug(world, n)}`,
        ),
      before: restore,
      rows,
    },
  ],
};
