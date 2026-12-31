import type { Domain, World } from "./cases";
import { FORM, form, png } from "./forms";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-ph-${name}`;
const day = (back: number) => ago(back, "day").toISOString().slice(0, 10);

const nomination = (
  world: World,
  name: string,
  userId: string,
  back: number,
  votes: number,
) => ({
  id: id(world, name),
  userId,
  dayKey: day(back),
  imageUrl: `/img/${name}.webp`,
  caption: `A "${name}" é`,
  votes,
  createdAt: ago(back, "day"),
});

/** `member` has not voted today, `other` has a photo on the board. */
async function reset(world: World) {
  const { db, ids } = world;
  const like = `${id(world, "")}%`;
  await db.query('delete from photo_vote where "nominationId" like $1', [like]);
  await put(db, "photo_nomination", [
    nomination(world, "theirs", ids.other, 0, 0),
    nomination(world, "mine", ids.member, 0, 0),
  ]);
  await db.query(
    'update photo_nomination set votes = 0 where id like $1 and "dayKey" = $2',
    [like, day(0)],
  );
}

const rows = (world: World) => [
  {
    text: 'select "nominationId", "userId", "dayKey" from photo_vote where "nominationId" like $1 order by 1, 2',
    values: [`${id(world, "")}%`],
  },
  {
    text: "select id, votes from photo_nomination where id like $1 order by id",
    values: [`${id(world, "")}%`],
  },
];

export const photo: Domain = {
  name: "photo",
  async seed(world) {
    const { db, ids } = world;
    const names = ["a", "b", "c", "d"];
    await people(
      db,
      names.map((name) => ({ id: id(world, name), name: `Photo ${name}` })),
    );
    await put(
      db,
      "photo_nomination",
      names.flatMap((name, i) => [
        nomination(world, `y-${name}`, id(world, name), 1, i % 3),
        nomination(world, `w-${name}`, id(world, name), 7, i),
        nomination(world, `old-${name}`, id(world, name), 8, 9),
      ]),
    );
    await reset(world);
    await put(db, "photo_vote", [
      {
        id: id(world, "v1"),
        nominationId: id(world, "mine"),
        userId: ids.admin,
        dayKey: day(0),
      },
    ]);
    return {};
  },
  cases: [
    { endpoint: "GET /api/photo-of-the-day", paths: ["/api/photo-of-the-day"] },
    {
      endpoint: "POST /api/photo-of-the-day/vote",
      atOnce: true,
      paths: ["/api/photo-of-the-day/vote"],
      bodies: (world) => [
        { nominationId: id(world, "theirs") },
        { nominationId: id(world, "mine") },
        { nominationId: id(world, "y-a") },
        { nominationId: "nothing" },
        { nominationId: "x".repeat(41) },
        {},
      ],
      before: reset,
      rows,
    },
    {
      endpoint: "DELETE /api/photo-of-the-day/$id",
      paths: (world) =>
        ["theirs", "mine", "nothing"].map(
          (name) => `/api/photo-of-the-day/${id(world, name)}`,
        ),
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/photo-of-the-day",
      paths: ["/api/photo-of-the-day"],
      headers: () => [FORM],
      bodies: [
        form({ image: png(40, 30), caption: '  A "new" é  ' }),
        form({ image: png(40, 30), caption: png(1, 1) }),
        form({ image: Buffer.from("no picture") }),
        form({ image: "text" }),
      ],
      // Everybody but `member` and `other` has none yet today.
      before: async (world) => {
        await reset(world);
        await world.db.query(
          'delete from photo_nomination where "userId" = any($1) and id not like $2',
          [Object.values(world.ids), `${id(world, "")}%`],
        );
      },
      rows: (world) => [
        {
          text: 'select "userId", caption from photo_nomination where "userId" = any($1) order by 1',
          values: [Object.values(world.ids)],
        },
      ],
    },
  ],
};
