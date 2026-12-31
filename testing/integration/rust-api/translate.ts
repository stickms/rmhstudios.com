import type { Domain, World } from "./cases";
import { insert } from "./insert";

const at = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 20)}-s-${name}`;

async function put(world: World) {
  const { db, ids } = world;
  await db.query(
    `delete from translation_suggestion where "userId" = any($1)`,
    [Object.values(ids)],
  );
  const row = (
    name: string,
    userId: string,
    votes: number,
    status = "open",
  ) => ({
    id: at(world, name),
    userId,
    locale: "sv",
    ns: "common",
    key: name,
    text: "t",
    votes,
    status,
  });
  await insert(db, "translation_suggestion", [
    row("theirs", ids.other, 0),
    row("voted", ids.other, 1),
    row("mine", ids.member, 0),
    row("done", ids.other, 0, "accepted"),
  ]);
  await insert(db, "translation_vote", [
    {
      id: at(world, "v"),
      suggestionId: at(world, "voted"),
      userId: ids.member,
    },
  ]);
}

export const translate: Domain = {
  name: "translate",
  cases: [
    {
      endpoint: "POST /api/translate/vote",
      paths: ["/api/translate/vote"],
      before: put,
      bodies: (world) => [
        ...["theirs", "voted", "mine", "done", "none"].map((name) => ({
          suggestionId: at(world, name),
        })),
        { suggestionId: "" },
        { suggestionId: "a".repeat(41) },
        { suggestionId: 1 },
        {},
      ],
      rows: ({ ids }) => [
        {
          text: `select key, votes, status from translation_suggestion where "userId" = any($1) order by key`,
          values: [Object.values(ids)],
        },
        {
          text: `select "suggestionId", "userId" from translation_vote where "userId" = any($1) order by 1, 2`,
          values: [Object.values(ids)],
        },
      ],
    },
  ],
};
