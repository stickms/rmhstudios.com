import type { Domain, World } from "./cases";
import { insert } from "./insert";
import { ago, people } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-o-${name}`;

/** The member's circle and who may be in it, as they began. */
async function reset(world: World) {
  const { db, ids } = world;
  await db.query('delete from close_friend where "ownerId" = any($1)', [
    Object.values(ids),
  ]);
  await insert(db, "close_friend", [
    { ownerId: ids.member, memberId: id(world, "followed"), addedAt: ago(1) },
    { ownerId: ids.member, memberId: id(world, "unfollowed"), addedAt: ago(2) },
  ]);
}

export const circle: Domain = {
  name: "circle",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(db, [
      { id: at("followed"), name: "Followed" },
      { id: at("follower"), name: null },
      { id: at("unfollowed"), name: "Unfollowed" },
      { id: at("stranger"), name: "Stranger" },
    ]);
    await insert(db, "follow", [
      {
        id: at("f1"),
        followerId: ids.member,
        followingId: at("followed"),
        createdAt: ago(1, "minute"),
      },
      {
        id: at("f2"),
        followerId: at("follower"),
        followingId: ids.member,
        createdAt: ago(2, "minute"),
      },
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/circle",
      paths: ["/api/circle"],
      before: reset,
      // Node asks for the accounts in no order.
      anyOrder: ["members", "candidates"],
    },
    {
      endpoint: "PUT /api/circle",
      paths: ["/api/circle"],
      bodies: (world) => [
        {
          userIds: [
            id(world, "followed"),
            id(world, "follower"),
            id(world, "followed"),
          ],
        },
        { userIds: [] },
        { userIds: [world.ids.member, id(world, "followed")] },
        { userIds: [id(world, "unfollowed")] },
        { userIds: [id(world, "followed"), id(world, "stranger")] },
        { userIds: [""] },
        { userIds: ["x".repeat(65)] },
        { userIds: Array.from({ length: 151 }, (_, i) => `n${i}`) },
        { userIds: "x" },
        {},
      ],
      before: reset,
      rows: (world) => [
        {
          text: 'select "ownerId", "memberId" from close_friend where "ownerId" = any($1) order by 1, 2',
          values: [Object.values(world.ids)],
        },
      ],
    },
  ],
};
