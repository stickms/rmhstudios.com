import type { Case, Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;

/** The rows the writes change, put back before each request. */
async function restore(world: World) {
  const { member, other, admin, banned } = world.ids;
  const all = [member, other, admin, banned];
  await world.db.query(`delete from user_birthday where "userId" = any($1)`, [
    all,
  ]);
  await put(world.db, "user_birthday", [
    { userId: member, month: 2, day: 29, updatedAt: ago(1, "day") },
    { userId: at(world, "friend"), month: 1, day: 1, updatedAt: ago(1, "day") },
  ]);
  await put(world.db, "kudos", [
    {
      id: at(world, "kd1"),
      fromId: other,
      toId: member,
      reason: "made kd1",
      createdAt: ago(9, "day"),
    },
    {
      id: at(world, "kd2"),
      fromId: member,
      toId: other,
      reason: "made kd2",
      createdAt: ago(9, "day"),
    },
    {
      id: at(world, "kd3"),
      fromId: other,
      toId: admin,
      reason: "made kd3",
      createdAt: ago(9, "day"),
    },
  ]);
  await world.db.query(`delete from close_friend where "ownerId" = any($1)`, [
    all,
  ]);
  await put(world.db, "close_friend", [
    { ownerId: member, memberId: other },
    { ownerId: member, memberId: at(world, "friend") },
  ]);
  await world.db.query(
    `update content_award set hidden = false where id like $1`,
    [`${member}-%`],
  );
}

const rows: Case["rows"] = (world) => [
  {
    text: `select "userId", month, day, "lastNotifiedYear" from user_birthday where "userId" = any($1) order by 1`,
    values: [Object.values(world.ids)],
  },
  {
    text: `select id from kudos where id like $1 order by 1`,
    values: [`${world.ids.member}-%`],
  },
  {
    text: `select "ownerId", "memberId" from close_friend where "ownerId" = any($1) order by 1, 2`,
    values: [Object.values(world.ids)],
  },
  {
    text: `select id, hidden from content_award where id like $1 order by 1`,
    values: [`${world.ids.member}-%`],
  },
];

export const gifting: Domain = {
  name: "gifting",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const id = (name: string) => `${member}-${name}`;
    const person = (name: string, extra = {}) => ({
      id: id(name),
      name: `${name} "👍"`,
      email: `${id(name)}@x.test`,
      ...extra,
    });
    await people(world.db, [
      person("friend", {
        handle: `friend_${member.slice(0, 8).toLowerCase()}`,
      }),
      person("fan"),
      person("blocked"),
    ]);
    await put(world.db, "user_block", [
      { id: id("gblock"), blockerId: id("blocked"), blockedId: member },
    ]);
    await put(world.db, "follow", [
      {
        id: id("gf1"),
        followerId: member,
        followingId: other,
        createdAt: ago(3, "day"),
      },
      {
        id: id("gf2"),
        followerId: member,
        followingId: admin,
        createdAt: ago(2, "day"),
      },
      {
        id: id("gf3"),
        followerId: id("fan"),
        followingId: member,
        createdAt: ago(2, "day"),
      },
    ]);
    await put(
      world.db,
      "kudos",
      Array.from({ length: 24 }, (_, n) => ({
        id: id(`k${String(n).padStart(2, "0")}`),
        fromId: n % 2 ? other : admin,
        toId: id("friend"),
        reason: `Thanks "${n}" 👍`,
        createdAt: ago(5 + (n >> 1), "day"),
      })),
    );
    await put(world.db, "kudos", [
      {
        id: id("today"),
        fromId: other,
        toId: banned,
        reason: "today",
        createdAt: new Date(),
      },
    ]);
    const award = (name: string, awardId: string, extra = {}) => ({
      id: id(name),
      awardId,
      giverId: admin,
      entityType: "rmhark",
      entityId: id("awarded"),
      createdAt: ago(1, "day"),
      ...extra,
    });
    await put(world.db, "rmheet", [
      {
        id: id("awarded"),
        userId: member,
        content: "awarded",
        updatedAt: new Date(),
      },
    ]);
    await put(world.db, "content_award", [
      award("a1", "gold"),
      award("a2", "gold"),
      award("a3", "heart"),
      award("a4", "star", { hidden: true }),
      award("a5", "bronze", { entityType: "guide" }),
    ]);
    return { gifting: member };
  },
  cases: [
    {
      endpoint: "GET /api/birthday",
      paths: ["/api/birthday"],
      before: restore,
    },
    {
      endpoint: "PUT /api/birthday",
      paths: ["/api/birthday"],
      bodies: [
        { month: 1, day: 1 },
        { month: 12, day: 31 },
        { month: 2, day: 29 },
        { month: 2, day: 30 },
        { month: 13, day: 1 },
        { month: 4, day: 1.5 },
        { month: "4", day: 1 },
        {},
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "DELETE /api/birthday",
      paths: ["/api/birthday"],
      before: restore,
      rows,
    },
    {
      endpoint: "GET /api/birthday/next",
      paths: (world) => {
        const handle = `friend_${world.ids.member.slice(0, 8).toLowerCase()}`;
        return [
          `/api/birthday/next?handle=${handle}`,
          `/api/birthday/next?handle=%20@${handle.toUpperCase()}%20`,
          "/api/birthday/next?handle=nobody_at_all",
          "/api/birthday/next?handle=",
          "/api/birthday/next",
          `/api/birthday/next?handle=${"x".repeat(41)}`,
        ];
      },
      before: restore,
    },
    {
      endpoint: "DELETE /api/kudos/$id",
      paths: (world) =>
        ["kd1", "kd2", "kd3", "none"].map((n) => `/api/kudos/${at(world, n)}`),
      before: restore,
      rows,
    },
    {
      endpoint: "GET /api/profile/$id/kudos",
      paths: (world) => [
        `/api/profile/${at(world, "friend")}/kudos`,
        `/api/profile/${at(world, "friend")}/kudos?cursor=`,
        `/api/profile/${at(world, "friend")}/kudos?cursor=${at(world, "k18")}`,
        `/api/profile/${at(world, "friend")}/kudos?cursor=${at(world, "today")}`,
        `/api/profile/${at(world, "friend")}/kudos?cursor=nothing`,
        `/api/profile/${at(world, "friend")}/kudos?cursor=${"x".repeat(65)}`,
        `/api/profile/${at(world, "fan")}/kudos`,
        `/api/profile/${at(world, "blocked")}/kudos`,
        `/api/profile/${world.ids.banned}/kudos`,
        `/api/profile/${world.ids.member}/kudos`,
        "/api/profile/nobody/kudos",
      ],
    },
    {
      endpoint: "GET /api/circle",
      paths: ["/api/circle"],
      before: restore,
      anyOrder: ["members", "candidates"],
      fresh: true,
    },
    {
      endpoint: "PUT /api/circle",
      paths: ["/api/circle"],
      bodies: (world) => [
        {
          userIds: [
            world.ids.other,
            world.ids.admin,
            world.ids.other,
            world.ids.member,
          ],
        },
        { userIds: [at(world, "fan")] },
        { userIds: [] },
        { userIds: [at(world, "blocked")] },
        { userIds: ["nobody"] },
        { userIds: [""] },
        { userIds: Array.from({ length: 151 }, (_, n) => `n${n}`) },
        {},
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "GET /api/awards",
      paths: (world) => [
        `/api/awards?entityType=rmhark&entityId=${at(world, "awarded")}`,
        `/api/awards?entityType=guide&entityId=${at(world, "awarded")}`,
        `/api/awards?entityType=comment&entityId=${at(world, "awarded")}`,
        `/api/awards?entityType=other&entityId=x`,
        "/api/awards?entityType=rmhark&entityId=",
        "/api/awards",
      ],
    },
    {
      endpoint: "POST /api/awards/$id/hide",
      paths: (world) =>
        ["a1", "a5", "none"].map((n) => `/api/awards/${at(world, n)}/hide`),
      bodies: [{}],
      before: restore,
      rows,
    },
  ],
};
