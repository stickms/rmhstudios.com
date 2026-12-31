import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;
const handle = (world: World, name: string) =>
  `${name}_${world.ids.member.slice(0, 6).toLowerCase()}`;

/** A cursor whose time is in no spelling of ours. */
const nodes = (suffix: string) => (world: World) => [
  `/api/profile/${at(world, "open")}/${suffix}?limit=%203%20&cursor=nonsense`,
];

const paths = (suffix: string) => (world: World) => [
  ...["open", "friends", "closed"].map(
    (n) => `/api/profile/${at(world, n)}/${suffix}`,
  ),
  `/api/profile/${handle(world, "fl-open")}/${suffix}`,
  `/api/profile/${at(world, "open")}/${suffix}?limit=3`,
  `/api/profile/${at(world, "open")}/${suffix}?limit=0`,
  `/api/profile/${at(world, "open")}/${suffix}?limit=2.5`,
  `/api/profile/${at(world, "open")}/${suffix}?cursor=2000-01-01T00:00:00.000Z`,
  `/api/profile/${at(world, "open")}/${suffix}?cursor=2999-01-01T00:00:00.000Z_z`,
  `/api/profile/${world.ids.member}/${suffix}`,
  `/api/profile/nobody/${suffix}`,
];

export const followLists: Domain = {
  name: "follow-lists",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const id = (name: string) => `${member}-${name}`;
    const names = ["open", "friends", "closed", "blocker", "plain"];
    await people(
      world.db,
      names.map((name) => ({
        id: id(name),
        name: `FL ${name} 👍`,
        handle: name === "open" ? handle(world, "fl-open") : null,
        email: `fl-${id(name)}@x.test`,
      })),
    );
    await put(world.db, "user_profile", [
      {
        id: id("flp-friends"),
        userId: id("friends"),
        followListVisibility: "mutuals",
        updatedAt: new Date(),
      },
      {
        id: id("flp-closed"),
        userId: id("closed"),
        followListVisibility: "me",
        updatedAt: new Date(),
      },
    ]);
    await put(world.db, "user_block", [
      { id: id("flblock"), blockerId: id("blocker"), blockedId: member },
    ]);
    const everyone = [member, other, admin, banned, id("blocker"), id("plain")];
    const follows = ["open", "friends", "closed"].flatMap((owner) =>
      everyone.flatMap((user, n) => [
        {
          id: id(`fl-${owner}-a${n}`),
          followerId: user,
          followingId: id(owner),
          createdAt: ago(10 + (n >> 1), "day"),
        },
        {
          id: id(`fl-${owner}-b${n}`),
          followerId: id(owner),
          followingId: user,
          createdAt: ago(10 + (n >> 1), "day"),
        },
      ]),
    );
    await put(world.db, "follow", follows);
    return { "follow-lists": member };
  },
  cases: [
    {
      endpoint: "GET /api/profile/$id/followers",
      paths: paths("followers"),
      nodes: nodes("followers"),
    },
    {
      endpoint: "GET /api/profile/$id/following",
      paths: paths("following"),
      nodes: nodes("following"),
    },
  ],
};
