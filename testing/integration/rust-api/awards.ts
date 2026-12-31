import type { Domain, World } from "./cases";
import { insert } from "./insert";
import { ago, people } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-a-${name}`;

const given = (world: World) => {
  const at = (name: string) => id(world, name);
  const award = (
    name: string,
    awardId: string,
    entityType: string,
    entityId: string,
    hidden = false,
  ) => ({
    id: at(name),
    awardId,
    giverId: at("giver"),
    anonymous: false,
    hidden,
    entityType,
    entityId,
    createdAt: ago(1, "hour"),
  });
  return [
    award("g1", "gold", "rmhark", at("mine")),
    award("g2", "gold", "rmhark", at("mine")),
    award("g3", "star", "rmhark", at("mine")),
    award("g4", "star", "rmhark", at("mine"), true),
    award("t1", "bronze", "rmhark", at("theirs")),
    award("c1", "bronze", "comment", at("comment")),
    award("u1", "bronze", "guide", at("mine")),
    award("n1", "bronze", "rmhark", at("nothing")),
  ];
};

/** The awards as they began. */
async function reset(world: World) {
  await world.db.query("delete from content_award where id like $1", [
    `${world.ids.member}-a-%`,
  ]);
  await insert(world.db, "content_award", given(world));
}

export const awards: Domain = {
  name: "awards",
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(db, [{ id: at("giver"), name: "Giver" }]);
    await insert(db, "rmheet", [
      {
        id: at("mine"),
        userId: ids.member,
        content: "x",
        updatedAt: new Date(),
      },
      {
        id: at("theirs"),
        userId: ids.other,
        content: "x",
        updatedAt: new Date(),
      },
    ]);
    await insert(db, "rmheet_comment", [
      {
        id: at("comment"),
        rmheetId: at("theirs"),
        userId: ids.member,
        content: "x",
        updatedAt: new Date(),
      },
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/awards",
      paths: (world) => [
        `/api/awards?entityType=rmhark&entityId=${id(world, "mine")}`,
        `/api/awards?entityType=comment&entityId=${id(world, "comment")}`,
        "/api/awards?entityType=rmhark&entityId=nothing",
        "/api/awards?entityType=rmhark&entityId=",
        "/api/awards?entityType=post&entityId=x",
        "/api/awards?entityId=x",
        "/api/awards",
      ],
      before: reset,
      // Two awards of as many gifts, in whatever order the database groups them.
      anyOrder: ["groups"],
    },
    {
      endpoint: "POST /api/awards/$id/hide",
      paths: (world) =>
        ["g1", "t1", "c1", "u1", "n1", "nothing"].map(
          (name) => `/api/awards/${id(world, name)}/hide`,
        ),
      before: reset,
      rows: (world) => [
        {
          text: "select id, hidden from content_award where id like $1 order by 1",
          values: [`${world.ids.member}-a-%`],
        },
      ],
    },
  ],
};
