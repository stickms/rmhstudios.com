import type { Domain, World } from "./cases";
import { put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-rv-${name}`;

async function reset(world: World) {
  const { db } = world;
  await db.query('delete from game_review_vote where "reviewId" like $1', [
    `${id(world, "")}%`,
  ]);
  await put(db, "game_review_vote", [
    {
      reviewId: id(world, "theirs"),
      userId: world.ids.member,
      helpful: true,
    },
  ]);
}

const rows = (world: World) => [
  {
    text: 'select "reviewId", "userId", helpful from game_review_vote where "reviewId" like $1 order by 1, 2',
    values: [`${id(world, "")}%`],
  },
];

const paths = (world: World) =>
  ["theirs", "mine", "removed", "nothing"].map(
    (name) => `/api/reviews/${id(world, name)}/vote`,
  );

export const reviews: Domain = {
  name: "reviews",
  async seed(world) {
    const { db, ids } = world;
    const review = (name: string, userId: string, more = {}) => ({
      id: id(world, name),
      userId,
      gameId: `rv-${name}`,
      stars: 4,
      updatedAt: new Date(),
      ...more,
    });
    await put(db, "game_review", [
      review("theirs", ids.other),
      review("mine", ids.member),
      review("removed", ids.admin, { moderatedAt: new Date() }),
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "POST /api/reviews/$id/vote",
      atOnce: true,
      paths,
      bodies: [{ helpful: false }, { helpful: true }, { helpful: "yes" }, {}],
      before: reset,
      rows,
    },
    { endpoint: "DELETE /api/reviews/$id/vote", paths, before: reset, rows },
  ],
};
