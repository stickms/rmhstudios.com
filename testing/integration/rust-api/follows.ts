import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-f-${name}`;

/** Three of the crowd follow the member again, with the notices and counts that began. */
async function restoreFollowers(world: World) {
  const { db, ids } = world;
  const crowd = [1, 2, 4].map((i) => id(world, `c${i}`));
  await put(
    db,
    "follow",
    crowd.map((followerId, i) => ({
      id: id(world, `e${[1, 2, 4][i]}`),
      followerId,
      followingId: ids.member,
      createdAt: ago([0, 1, 2][i]!, "minute"),
    })),
  );
  await db.query('delete from follow_event where "followingId" = $1', [
    ids.member,
  ]);
  await put(
    db,
    "notification",
    crowd.map((actorId, i) => ({
      id: id(world, `n${i}`),
      userId: ids.member,
      actorId,
      type: "FOLLOW",
      entityType: "user",
      entityId: actorId,
      read: i === 2,
      createdAt: ago(1, "hour"),
    })),
  );
  await db.query(
    'update "user" set "followerCount" = 48, "followingCount" = 35 where id = $1',
    [ids.member],
  );
  await db.query('update "user" set "followingCount" = 1 where id = any($1)', [
    crowd,
  ]);
}

/** Beside whom the posts have follow each other: forty who follow `member`, and some whom `member` follows. */
export const follows: Domain = {
  name: "follows",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    const crowd = Array.from({ length: 40 }, (_, i) => at(`c${i}`));
    const special = [
      "quiet",
      "old",
      "hidden",
      "secret-comment",
      "comment",
      "gone",
      "nobody",
    ];
    await people(db, [
      // Some with no name, and some of one name, which their ids then order.
      ...crowd.map((id, i) => ({
        id,
        name: i % 9 ? `Crowd ${i % 5} ${i % 2 ? "É" : "e"}` : null,
        handle: `${id.toLowerCase()}h`,
        username: i % 3 ? null : `${id}_${i}%`,
        isVerified: i % 4 === 0,
        image: i % 2 ? "/a.png" : null,
      })),
      ...special.map((name) => ({ id: at(name), name: `Special ${name}` })),
    ]);
    await put(db, "user_profile", [
      {
        id: crowd[1],
        userId: crowd[1],
        displayName: "aa 50%_\\x",
        customImage: "/mine.png",
        updatedAt: new Date(),
      },
      {
        id: crowd[2],
        userId: crowd[2],
        displayName: "ZZ",
        updatedAt: new Date(),
      },
    ]);
    const all = [...crowd, ...special.map(at)];
    await put(db, "follow", [
      ...all.map((followerId, i) => ({
        id: at(`e${i}`),
        followerId,
        followingId: ids.member,
        createdAt: ago((i >> 1) * 60_000),
      })),
      ...all
        .filter((_, i) => i % 3 || i > 39)
        .map((followingId, i) => ({
          id: at(`o${i}`),
          followerId: ids.member,
          followingId,
          createdAt: ago((i >> 2) * 60_000),
        })),
      {
        id: at("back"),
        followerId: ids.other,
        followingId: ids.member,
        createdAt: ago(5, "day"),
      },
    ]);
    await db.query(
      'update "user" set "followerCount" = 48, "followingCount" = 35 where id = $1',
      [ids.member],
    );
    const post = (
      name: string,
      by: string,
      days: number,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      userId: at(by),
      content: "x",
      createdAt: ago(days, "day"),
      updatedAt: new Date(),
      ...more,
    });
    await put(db, "rmheet", [
      post("p1", "old", 100),
      post("p2", "hidden", 1, { audience: "PRIVATE" }),
      post("p3", "gone", 1, { deletedAt: new Date() }),
      post("p4", "c3", 2),
      post("p5", "quiet", 200),
      post("p6", "hidden", 1, { communityId: `${ids.member}-open` }),
    ]);
    await put(
      db,
      "rmheet_comment",
      (
        [
          ["q1", "secret-comment", "p2", 1],
          ["q2", "comment", "p1", 1],
          ["q3", "quiet", "p1", 95],
          ["q4", "gone", "p3", 1],
          ["q5", "nobody", "p6", 1],
        ] as const
      ).map(([name, by, on, days]) => ({
        id: at(name),
        rmheetId: at(on),
        userId: at(by),
        content: "x",
        createdAt: ago(days, "day"),
        updatedAt: new Date(),
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/follows",
      paths: (world) => {
        const cursor = (k: string, name: string) =>
          `&cursor=${encodeURIComponent(JSON.stringify({ k, id: id(world, name), more: 1 }))}`;
        const all = ["following", "followers"].flatMap((tab) =>
          ["all", "not-mutual", "inactive"].flatMap((filter) =>
            ["recent", "name", "active"].map(
              (sort) => `/api/follows?tab=${tab}&filter=${filter}&sort=${sort}`,
            ),
          ),
        );
        return [
          "/api/follows",
          ...all,
          ...all
            .filter((path) => path.includes("sort=name"))
            .map((path) => path + cursor("crowd 3 e", "e5")),
          ...all
            .filter((path) => !path.includes("sort=name"))
            .map((path) => path + cursor("2026-12-01T00:00:00.000Z", "e5")),
          `/api/follows?tab=followers&sort=active${cursor("1970-01-01T00:00:00.000Z", "e9")}`,
          "/api/follows?q=CROWD&tab=followers",
          "/api/follows?q=50%25_%5C&tab=followers",
          "/api/follows?q=%25&tab=followers",
          "/api/follows?q=%00%20zz%7f&tab=followers",
          `/api/follows?q=${"x".repeat(80)}`,
          `/api/follows?q=${"x".repeat(81)}`,
          "/api/follows?tab=all",
          "/api/follows?tab=",
          "/api/follows?filter=x",
          "/api/follows?sort=x",
          "/api/follows?cursor=",
          "/api/follows?cursor=x",
          "/api/follows?cursor=%7B%22k%22%3A1%2C%22id%22%3A%22x%22%7D",
          "/api/follows?cursor=%7B%22k%22%3A%22x%22%2C%22id%22%3A%22x%22%7D",
          `/api/follows?cursor=${"x".repeat(401)}`,
        ];
      },
    },
    {
      endpoint: "POST /api/follows/remove",
      paths: ["/api/follows/remove"],
      bodies: (world) => [
        {
          followerIds: [
            id(world, "c1"),
            ` ${id(world, "c2")} `,
            id(world, "c1"),
          ],
        },
        { followerIds: [id(world, "c4"), "nobody", world.ids.member, "  "] },
        { followerIds: [] },
        { followerIds: [""] },
        { followerIds: Array.from({ length: 201 }, (_, i) => `n${i}`) },
        {},
      ],
      together: true,
      before: restoreFollowers,
      rows: (world) => {
        const who = [
          world.ids.member,
          ...[1, 2, 4].map((i) => id(world, `c${i}`)),
        ];
        return [
          {
            text: 'select "followerId", "followingId" from follow where "followingId" = $1 order by 1',
            values: [world.ids.member],
          },
          {
            text: 'select id, "followerCount", "followingCount" from "user" where id = any($1) order by 1',
            values: [who],
          },
          {
            text: 'select "followerId", "followingId", kind from follow_event where "followingId" = $1 order by 1, id',
            values: [world.ids.member],
          },
          {
            text: "select id, read from notification where \"userId\" = $1 and type = 'FOLLOW' order by 1",
            values: [world.ids.member],
          },
        ];
      },
    },
  ],
};
