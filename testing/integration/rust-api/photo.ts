import type { Case, Domain, World } from "./cases";
import { put } from "./rows";

const at = (world: World, name: string) =>
  `${world.ids.member}-${name}`.slice(-40);
const today = () => new Date().toISOString().slice(0, 10);
const names = ["ph-mine", "ph-theirs", "ph-old"];

async function restore(world: World) {
  const { member, other, admin, banned } = world.ids;
  const ids = names.map((name) => at(world, name));
  await world.db.query(
    `delete from photo_nomination where id = any($1) or "userId" = any($2)`,
    [ids, [member, other]],
  );
  await world.db.query(`delete from photo_vote where "userId" = any($1)`, [
    [member, other, admin, banned],
  ]);
  const nomination = (name: string, userId: string, dayKey: string) => ({
    id: at(world, name),
    userId,
    dayKey,
    imageUrl: "/x.webp",
    votes: 1,
  });
  await put(world.db, "photo_nomination", [
    nomination("ph-mine", member, today()),
    nomination("ph-theirs", other, today()),
    nomination("ph-old", other, "2000-01-01"),
  ]);
  await put(world.db, "photo_vote", [
    {
      id: at(world, "ph-vote"),
      nominationId: at(world, "ph-mine"),
      userId: admin,
      dayKey: today(),
    },
  ]);
}

const rows: Case["rows"] = (world) => [
  {
    text: `select id, votes from photo_nomination where id = any($1) order by 1`,
    values: [names.map((n) => at(world, n))],
  },
  {
    text: `select "nominationId", "userId", "dayKey" from photo_vote where "nominationId" = any($1) order by 1, 2`,
    values: [names.map((n) => at(world, n))],
  },
];

export const photo: Domain = {
  name: "photo",
  cases: [
    {
      endpoint: "POST /api/photo-of-the-day/vote",
      paths: ["/api/photo-of-the-day/vote"],
      bodies: (world) => [
        { nominationId: at(world, "ph-theirs") },
        { nominationId: at(world, "ph-mine") },
        { nominationId: at(world, "ph-old") },
        { nominationId: "nothing" },
        { nominationId: "" },
        {},
      ],
      before: restore,
      rows,
    },
    {
      endpoint: "DELETE /api/photo-of-the-day/$id",
      paths: (world) =>
        [...names, "nothing"].map(
          (n) => `/api/photo-of-the-day/${at(world, n)}`,
        ),
      before: restore,
      rows,
    },
  ],
};
