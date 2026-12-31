import type { Case, Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;

async function restore(world: World) {
  const { member, other } = world.ids;
  await world.db.query(
    `update user_profile set "statusEmoji" = 'x', "statusText" = 'was', "statusExpires" = null, "statusAuto" = true
      where "userId" = $1`,
    [member],
  );
  await world.db.query(`delete from user_profile where "userId" = $1`, [other]);
  await put(world.db, "creator_membership", [
    {
      id: at(world, "ms"),
      creatorId: at(world, "pr-open"),
      supporterId: member,
      priceCoins: 10,
      expiresAt: ago(-9, "day"),
    },
  ]);
}

const rows: Case["rows"] = (world) => [
  {
    text: `select "userId", "statusEmoji", "statusText", "statusAuto", "statusExpires" is null as forever
      from user_profile where "userId" = any($1) order by 1`,
    values: [Object.values(world.ids)],
  },
  {
    text: `select id from creator_membership where id like $1 order by 1`,
    values: [`${world.ids.member}-%`],
  },
];

export const profileReads: Domain = {
  name: "profile-reads",
  async seed(world) {
    const { member, other, banned } = world.ids;
    const id = (name: string) => `${member}-${name}`;
    const updatedAt = new Date();
    const names = ["pr-open", "pr-hidden", "pr-none", "pr-blocker"];
    await people(
      world.db,
      names.map((name) => ({
        id: id(name),
        name: `${name} 👍`,
        email: `${id(name)}@x.test`,
      })),
    );
    await put(world.db, "user_profile", [
      { id: id("prp-open"), userId: id("pr-open"), showLikes: true, updatedAt },
      {
        id: id("prp-hidden"),
        userId: id("pr-hidden"),
        showLikes: false,
        updatedAt,
      },
      {
        id: id("prp-blocker"),
        userId: id("pr-blocker"),
        showLikes: true,
        updatedAt,
      },
    ]);
    await put(world.db, "user_block", [
      { id: id("prblock"), blockerId: id("pr-blocker"), blockedId: member },
    ]);
    const posts: Record<string, unknown>[] = [
      {},
      { audience: "FOLLOWERS" },
      { deletedAt: updatedAt },
      { expiresAt: ago(1, "day") },
      { expiresAt: ago(-1, "day") },
      { unlockPrice: 5 },
      { userId: banned },
      { userId: member },
      ...Array.from({ length: 16 }, (_, n) => ({
        createdAt: ago(n * 9, "day"),
      })),
    ];
    await put(
      world.db,
      "rmheet",
      posts.map((post, n) => ({
        id: id(`pr${String(n).padStart(2, "0")}`),
        userId: other,
        content: `Liked ${n}`,
        createdAt: ago(2, "day"),
        updatedAt,
        ...post,
      })),
    );
    await put(
      world.db,
      "rmheet_like",
      ["pr-open", "pr-hidden", "pr-blocker"].flatMap((owner) =>
        posts.map((_, n) => ({
          id: id(`like-${owner}-${n}`),
          userId: id(owner),
          rmheetId: id(`pr${String(n).padStart(2, "0")}`),
          createdAt: ago(100 - n, "minute"),
        })),
      ),
    );
    return { "profile-reads": member };
  },
  cases: [
    { endpoint: "GET /api/profile/me", paths: ["/api/profile/me"] },
    {
      endpoint: "PUT /api/profile/status",
      paths: ["/api/profile/status"],
      bodies: [
        { emoji: " 🎮 ", text: " playing ", expiresIn: "today" },
        { text: "x", expiresIn: "30m", auto: true },
        { emoji: null, text: "  ", expiresIn: "1h" },
        {},
        { text: "y".repeat(81) },
        { expiresIn: "2h" },
        { auto: null },
        [],
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "DELETE /api/profile/status",
      paths: ["/api/profile/status"],
      before: restore,
      rows,
    },
    {
      endpoint: "GET /api/profile/$id/likes",
      paths: (world) => [
        ...["pr-open", "pr-hidden", "pr-none", "pr-blocker"].map(
          (n) => `/api/profile/${at(world, n)}/likes`,
        ),
        `/api/profile/${at(world, "pr-open")}/likes?limit=4`,
        `/api/profile/${at(world, "pr-open")}/likes?limit=4&cursor=${new Date(Date.now() - 85 * 60_000).toISOString()}`,
        "/api/profile/nobody/likes",
      ],
    },
    {
      endpoint: "GET /api/profile/$id/activity",
      paths: (world) => [
        `/api/profile/${world.ids.other}/activity`,
        `/api/profile/${at(world, "pr-blocker")}/activity`,
        "/api/profile/nobody/activity",
      ],
    },
    {
      endpoint: "DELETE /api/profile/$id/membership",
      paths: (world) => [
        `/api/profile/${at(world, "pr-open")}/membership`,
        "/api/profile/nobody/membership",
      ],
      before: restore,
      rows,
    },
  ],
};
