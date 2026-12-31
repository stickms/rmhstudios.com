import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-jm-${name}`;
const slug = ({ ids }: World, name: string) =>
  `jm-${ids.member
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "")
    .slice(0, 20)}-${name}`;

/** A vote that is open, one not open yet, one that closed, one that is settled, and a jam with none. */
const names = ["open", "before", "closed", "settled", "plain"];

async function reset(world: World) {
  const { db, ids } = world;
  await db.query('delete from game_jam_theme_vote where "jamId" = $1', [
    id(world, "open"),
  ]);
  await put(db, "game_jam_theme_vote", [
    {
      jamId: id(world, "open"),
      candidateId: id(world, "open-c0"),
      userId: ids.other,
    },
    {
      jamId: id(world, "open"),
      candidateId: id(world, "open-c1"),
      userId: ids.other,
    },
  ]);
}

const rows = (world: World) => [
  {
    text: 'select "userId", "candidateId" from game_jam_theme_vote where "jamId" = $1 order by 1, 2',
    values: [id(world, "open")],
  },
];

const paths = (world: World) =>
  [...names, "nothing"].map(
    (name) => `/api/jams/${slug(world, name)}/theme-vote`,
  );

export const jams: Domain = {
  name: "jams",
  async seed(world) {
    const { db, ids } = world;
    const voters = ["a", "b"].map((name) => id(world, name));
    await people(
      db,
      voters.map((voter) => ({ id: voter, name: "Voter" })),
    );
    const jam = (
      name: string,
      starts: number,
      more: Record<string, unknown> = {},
    ) => ({
      id: id(world, name),
      slug: slug(world, name),
      title: `Jam "${name}" é`,
      description: "A jam 🎉",
      theme: "Stored theme",
      startsAt: ago(-starts, "day"),
      submitEndsAt: ago(-starts - 3, "day"),
      ratingEndsAt: ago(-starts - 6, "day"),
      createdById: ids.admin,
      themeVoting: true,
      ...more,
    });
    await put(db, "game_jam", [
      jam("open", 10),
      jam("before", 20, { themeVoteOpensAt: ago(-5, "day") }),
      jam("closed", -1),
      jam("settled", -5, {
        theme: "settled theme 0",
        themeResolvedAt: ago(5, "day"),
      }),
      jam("plain", -20, { themeVoting: false }),
    ]);
    for (const name of names.slice(0, 4))
      await put(
        db,
        "game_jam_theme_candidate",
        [0, 1, 2, 3].map((position) => ({
          id: id(world, `${name}-c${position}`),
          jamId: id(world, name),
          text: `${name} theme ${position}`,
          position,
        })),
      );
    await put(
      db,
      "game_jam_theme_vote",
      ["closed", "settled"].flatMap((name) =>
        voters.map((userId) => ({
          jamId: id(world, name),
          candidateId: id(world, `${name}-c2`),
          userId,
        })),
      ),
    );
    await reset(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/jams", paths: ["/api/jams"], before: reset },
    {
      endpoint: "GET /api/jams/$slug/theme-vote",
      paths,
      before: reset,
      // Node reads the viewer's marks in no order.
      anyOrder: ["mine"],
    },
    {
      endpoint: "PUT /api/jams/$slug/theme-vote",
      atOnce: true,
      paths,
      bodies: (world) => {
        const c = (n: number) => id(world, `open-c${n}`);
        return [
          { candidateIds: [c(2), c(1), c(2)] },
          { candidateIds: [] },
          { candidateIds: [c(0), c(1), c(2), c(3)] },
          { candidateIds: [id(world, "closed-c0")] },
          { candidateIds: ["nothing"] },
          { candidateIds: [""] },
          { candidateIds: Array.from({ length: 8 }, () => c(0)) },
          {},
        ];
      },
      before: reset,
      rows,
    },
  ],
};
