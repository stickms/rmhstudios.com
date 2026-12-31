import type { Domain, World } from "./cases";
import { insert } from "./insert";
import { ago, people } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-v-${name}`;

const challenges = (world: World) => {
  const { ids } = world;
  const challenge = (
    name: string,
    challengerId: string,
    opponentId: string,
    age: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: id(world, name),
    game: "void-breaker",
    challengerId,
    opponentId,
    status: "pending",
    createdAt: ago(age, "hour"),
    ...more,
  });
  return [
    challenge("in", ids.other, ids.member, 1, {
      handicapKind: "hp",
      handicapAmount: 2,
      handicapUserId: ids.member,
      ratingGap: 260,
    }),
    challenge("out", ids.member, ids.other, 2, {
      handicapKind: "hp",
      handicapAmount: 1,
      handicapUserId: ids.other,
    }),
    challenge("on", ids.other, ids.member, 3, {
      status: "accepted",
      game: "chess",
    }),
    challenge("done", ids.member, ids.other, 4, { status: "done" }),
    challenge("others", ids.other, id(world, "third"), 5),
  ];
};

async function reset(world: World) {
  await world.db.query("delete from friendly_challenge where id like $1", [
    `${world.ids.member}-v-%`,
  ]);
  await insert(world.db, "friendly_challenge", challenges(world));
}

export const friendly: Domain = {
  name: "friendly",
  async seed(world) {
    await people(world.db, [{ id: id(world, "third"), name: "Third" }]);
    await reset(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/friendly", paths: ["/api/friendly"], before: reset },
    {
      endpoint: "POST /api/friendly/$id",
      paths: (world) =>
        ["in", "out", "on", "done", "others", "nothing"].map(
          (name) => `/api/friendly/${id(world, name)}`,
        ),
      bodies: [
        { action: "accept" },
        { action: "decline" },
        { action: "report", result: "win" },
        { action: "report", result: "loss" },
        { action: "report" },
        { action: "report", result: "draw" },
        { action: "cancel" },
        {},
      ],
      before: reset,
      rows: (world) => [
        {
          text: 'select id, status, "winnerId", "resolvedAt" from friendly_challenge where id like $1 order by 1',
          values: [`${world.ids.member}-v-%`],
        },
      ],
    },
    {
      endpoint: "POST /api/friendly",
      paths: ["/api/friendly"],
      bodies: (world) => [
        { game: "void-breaker", opponent: world.ids.other, handicap: true },
        { game: "altair", opponent: world.ids.other },
        { game: "chess", opponent: world.ids.other },
        { game: "altair", opponent: "nobody-at-all" },
        { game: "altair", opponent: world.ids.member },
        { game: "altair", opponent: "" },
        { game: "altair", opponent: world.ids.other, handicap: "yes" },
        {},
      ],
      before: async ({ db, ids }) => {
        // Every seeded one is named `-v-`: the rest were sent by a case before.
        await db.query('delete from friendly_challenge where "challengerId" = $1 and id not like $2', [
          ids.member,
          '%-v-%',
        ]);
      },
      rows: (world) => [
        {
          text: `select game, "challengerId", "opponentId", status, "handicapKind", "handicapAmount", "handicapUserId", "ratingGap"
            from friendly_challenge where "challengerId" = $1 and id not like $2 order by 1, 3`,
          values: [world.ids.member, '%-v-%'],
        },
      ],
      // A new id each time.
      unstable: ["id"],
    },
  ],
};
