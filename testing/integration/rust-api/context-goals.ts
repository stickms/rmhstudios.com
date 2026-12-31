/** Context notes under a post, and the community goals (`context_notes.rs`, `community_goals.rs`). */
import type { Domain, World } from "./cases";
import { insert } from "./insert";
import { ago } from "./rows";

const at = ({ ids }: World, name: string) =>
  `c${ids.member.toLowerCase().replace(/[^0-9a-z]/g, "")}n${name}`;
const then = (days: number) => ago(days, "day").toISOString();

/** Posts by `other`, one for each audience, and what became of others. */
const POSTS = [
  "public",
  "followers",
  "circle",
  "supporters",
  "private",
  "deleted",
  "inside",
  "mine",
] as const;

export const contextGoals: Domain = {
  name: "context-goals",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const id = (name: string) => at(world, name);
    await insert(db, "community", [
      {
        id: id("shut"),
        slug: `${id("shut")}-s`,
        name: "Notes shut",
        isPrivate: true,
        createdById: other,
      },
    ]);
    await insert(db, "community_member", [
      { id: id("shut-m"), communityId: id("shut"), userId: member },
    ]);
    await insert(
      db,
      "rmheet",
      POSTS.map((name) => ({
        id: id(name),
        userId: name === "mine" ? member : other,
        content: `A claim, ${name}`,
        audience: ["followers", "circle", "supporters", "private"].includes(
          name,
        )
          ? name.toUpperCase()
          : name === "mine"
            ? "PRIVATE"
            : "PUBLIC",
        communityId: name === "inside" ? id("shut") : null,
        deletedAt: name === "deleted" ? then(1) : null,
        createdAt: then(1),
        updatedAt: then(1),
      })),
    );
    await insert(
      db,
      "context_note",
      POSTS.flatMap((post) =>
        (
          [
            [member, true, false, 3],
            [other, true, false, 5],
            [admin, false, false, 0],
            [banned, false, true, 9],
          ] as const
        ).map(([authorId, visible, hidden, helpfulCount], i) => ({
          id: id(`${post}-n${i}`),
          postId: id(post),
          authorId,
          body: `Context ${i} "for" ${post}`,
          visible,
          hidden,
          helpfulCount,
          notCount: i,
          createdAt: then(4 - i),
        })),
      ),
    );
    await insert(db, "context_note_rating", [
      {
        id: id("r1"),
        noteId: id("public-n1"),
        raterId: member,
        helpful: false,
      },
      { id: id("r2"), noteId: id("public-n2"), raterId: member, helpful: true },
    ]);
    const goal = (name: string, days: number, more = {}) => ({
      id: id(`goal-${name}`),
      title: `Goal ${name}`,
      description: "A thing <b>",
      unlock: "It",
      targetCoins: 1000,
      raisedCoins: 250,
      deadline: "2099-01-01T00:00:00.000Z",
      createdById: admin,
      // Ahead of the goals of other domains.
      createdAt: `2098-01-0${days}T00:00:00.000Z`,
      ...more,
    });
    await insert(db, "community_goal", [
      goal("a", 1),
      goal("b", 2, { status: "REFUNDED", refundedAt: then(1) }),
      goal("c", 3, { raisedCoins: 0 }),
    ]);
    await insert(
      db,
      "community_goal_pledge",
      (
        [
          ["a", member, 100, null],
          ["a", member, 50, null],
          ["a", other, 100, null],
          ["b", member, 70, then(1)],
          ["b", other, 5, null],
        ] as const
      ).map(([name, userId, coins, refundedAt]) => ({
        goalId: id(`goal-${name}`),
        userId,
        coins,
        refundedAt,
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/context-notes",
      paths: (world) => [
        ...[...POSTS, "none"].map(
          (name) => `/api/context-notes?postId=${at(world, name)}`,
        ),
        "/api/context-notes",
        "/api/context-notes?postId=",
        `/api/context-notes?postId=${"x".repeat(41)}`,
        `/api/context-notes?postId=none&postId=${at(world, "public")}`,
      ],
    },
    { endpoint: "GET /api/community-goals", paths: ["/api/community-goals"] },
    {
      endpoint: "DELETE /api/context-notes/$id",
      paths: (world) =>
        ["public-gone", "public-n1", "none"].map(
          (name) => `/api/context-notes/${at(world, name)}`,
        ),
      // The only note that shows under a post of its own: taking it back takes the post's mark.
      before: async (world) => {
        // Its author takes it back, so it is put back.
        await insert(world.db, "context_note", [
          {
            id: at(world, "public-n1"),
            postId: at(world, "public"),
            authorId: world.ids.other,
            body: 'Context 1 "for" public',
            visible: true,
            helpfulCount: 5,
            notCount: 1,
            createdAt: then(3),
          },
        ]);
        await world.db.query(
          `update rmheet set "hasNote" = true, "updatedAt" = now() - interval '1 day' where id = $1`,
          [at(world, "lone")],
        );
        await insert(world.db, "rmheet", [
          {
            id: at(world, "lone"),
            userId: world.ids.other,
            content: "A lone claim",
            hasNote: true,
            updatedAt: then(1),
          },
        ]);
        await insert(world.db, "context_note", [
          {
            id: at(world, "public-gone"),
            postId: at(world, "lone"),
            authorId: world.ids.member,
            body: "Taken back",
            visible: true,
          },
        ]);
      },
      rows: (world) => [
        {
          text: `select id, "hasNote", "updatedAt" < now() - interval '1 hour' as untouched from rmheet where id = any($1) order by 1`,
          values: [[at(world, "lone"), at(world, "public")]],
        },
        {
          text: `select id from context_note where id = any($1) order by 1`,
          values: [[at(world, "public-gone"), at(world, "public-n1")]],
        },
      ],
    },
  ],
};
