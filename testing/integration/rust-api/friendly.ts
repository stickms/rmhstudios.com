import type { Case, Domain, World } from "./cases";
import { ago, put } from "./rows";

const at = (world: World, name: string) => `${world.ids.member}-${name}`;
const names = ["fc-in", "fc-out", "fc-acc", "fc-done", "fc-theirs"];

async function restore(world: World) {
  const { member, other, admin } = world.ids;
  await world.db.query(`delete from friendly_challenge where id like $1`, [
    `${member}-fc%`,
  ]);
  const challenge = (
    name: string,
    challengerId: string,
    opponentId: string,
    status: string,
  ) => ({
    id: at(world, name),
    game: "g",
    challengerId,
    opponentId,
    status,
    createdAt: ago(1, "day"),
  });
  await put(world.db, "friendly_challenge", [
    challenge("fc-in", other, member, "pending"),
    challenge("fc-out", member, other, "pending"),
    challenge("fc-acc", member, other, "accepted"),
    challenge("fc-done", member, other, "done"),
    challenge("fc-theirs", other, admin, "accepted"),
  ]);
}

const rows: Case["rows"] = (world) => [
  {
    text: `select id, status, "winnerId", "resolvedAt" is null as open from friendly_challenge where id like $1 order by 1`,
    values: [`${world.ids.member}-fc%`],
  },
];

export const friendly: Domain = {
  name: "friendly",
  cases: [
    {
      endpoint: "POST /api/friendly/$id",
      paths: (world) =>
        [...names, "nothing"].map((n) => `/api/friendly/${at(world, n)}`),
      bodies: [
        { action: "accept" },
        { action: "decline" },
        { action: "report", result: "win" },
        { action: "report", result: "loss" },
        { action: "report" },
        { action: "other" },
      ],
      before: restore,
      rows,
    },
  ],
};
