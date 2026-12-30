import type { Domain, World } from "./cases";
import { insert } from "./insert";

const day = (n: number) => new Date(Date.UTC(2026, 0, 1 + n)).toISOString();
const at = ({ ids }: World, name: string) =>
  `${ids.member.slice(0, 16)}-rc-${name}`;
const code = (world: World, name: string) =>
  `${world.ids.member.replace(/[^A-Za-z0-9]/g, "").slice(-8)}${name}`.slice(
    0,
    16,
  );
const parties = ["mine", "theirs", "full", "admins", "none"];
const paths = (tail: string) => (world: World) =>
  parties.map((name) => `/api/rmhcharacters/parties/${at(world, name)}${tail}`);

const putBack = async (world: World) => {
  const { db, ids } = world;
  const people = [ids.member, ids.other, ids.admin, ids.banned];
  await db.query(
    `delete from rmh_character_party where "ownerId" = any($1) or id like $2`,
    [people, `${ids.member.slice(0, 16)}-rc-%`],
  );
  await db.query(`delete from rmh_character where "userId" = any($1)`, [
    people,
  ]);
  const character = (name: string, userId: string, system = "dnd5e") => ({
    id: at(world, name),
    userId,
    system,
    name: `${name} é "1"`,
    data: {},
    updatedAt: day(1),
  });
  await insert(db, "rmh_character", [
    character("c-member", ids.member),
    character("c-second", ids.member),
    character("c-pf", ids.member, "pf2e"),
    character("c-other", ids.other),
    character("c-admin", ids.admin),
    character("c-banned", ids.banned),
  ]);
  const party = (
    name: string,
    ownerId: string,
    n: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    ownerId,
    name: `Party ${name}`,
    system: "dnd5e",
    inviteCode: code(world, name),
    createdAt: day(0),
    updatedAt: day(n),
    ...more,
  });
  await insert(db, "rmh_character_party", [
    party("mine", ids.member, 1, {
      turnIndex: 5,
      orderVersion: 2,
      initiative: [
        { id: "a", kind: "member", userId: ids.other, value: 12 },
        { id: "b", kind: "extra", name: " Goblin ", value: -3 },
        { id: "c", kind: "member", userId: "gone", value: 1 },
        { id: "d", kind: "nothing" },
      ],
    }),
    party("theirs", ids.other, 2),
    party("admins", ids.admin, 3),
    party("full", ids.banned, 4),
  ]);
  const seat = (partyName: string, userId: string, character: string) => ({
    partyId: at(world, partyName),
    userId,
    characterId: at(world, character),
    joinedAt: day(1),
  });
  await insert(db, "rmh_character_party_member", [
    seat("mine", ids.member, "c-member"),
    seat("mine", ids.other, "c-other"),
    seat("mine", ids.admin, "c-admin"),
    seat("theirs", ids.member, "c-member"),
  ]);
  const roll = (n: number, userId: string, more = {}) => ({
    id: at(world, `roll${String(n).padStart(2, "0")}`),
    partyId: at(world, "mine"),
    userId,
    characterId: at(world, userId === ids.other ? "c-other" : "c-second"),
    kind: "skill",
    label: "stealth",
    notation: "1d20+2",
    dice: [n % 20],
    modifier: 2,
    total: (n % 20) + 2,
    mode: "normal",
    visibility: n % 3 === 0 ? "gm" : n % 5 === 0 ? "secret" : "table",
    createdAt: day(n >> 2),
    ...more,
  });
  await insert(db, "rmh_character_party_roll", [
    ...Array.from({ length: 56 }, (_, n) =>
      roll(n, n % 2 ? ids.other : ids.member),
    ),
    roll(60, ids.member, { characterId: null, dice: null, dc: 12 }),
    roll(61, ids.other, { degree: "success" }),
    roll(62, ids.admin),
  ]);
};

const rows = (world: World) => {
  const people = [
    world.ids.member,
    world.ids.other,
    world.ids.admin,
    world.ids.banned,
  ];
  const like = `${world.ids.member.slice(0, 16)}-rc-%`;
  return [
    {
      // A new party's id and code are new with each run.
      text: `select "ownerId", name, system, initiative, "turnIndex", "orderVersion" from rmh_character_party
        where "ownerId" = any($1) order by "ownerId", name`,
      values: [people],
    },
    {
      text: `select "partyId", "userId", "characterId", "sheetShared" from rmh_character_party_member
        where "partyId" like $1 order by "partyId", "userId"`,
      values: [like],
    },
    {
      text: `select id from rmh_character where "userId" = any($1) order by id`,
      values: [people],
    },
  ];
};

const write = (
  endpoint: string,
  asked: (world: World) => string[],
  bodies: (world: World) => unknown[],
) => ({ endpoint, paths: asked, bodies, before: putBack, rows });

export const rmhcharacters: Domain = {
  name: "rmhcharacters",
  async seed(world) {
    await putBack(world);
    return {};
  },
  cases: [
    write(
      "DELETE /api/rmhcharacters/characters/$id",
      (world) =>
        ["c-member", "c-other", "none"].map(
          (name) => `/api/rmhcharacters/characters/${at(world, name)}`,
        ),
      () => [""],
    ),
    {
      endpoint: "GET /api/rmhcharacters/parties",
      before: putBack,
      paths: ["/api/rmhcharacters/parties"],
    },
    write(
      "POST /api/rmhcharacters/parties",
      () => ["/api/rmhcharacters/parties"],
      () => [
        { name: "  New é ", system: "pf2e" },
        { name: " ", system: "dnd5e" },
        { name: "x", system: "other" },
        {},
      ],
    ),
    write("PATCH /api/rmhcharacters/parties/$id", paths(""), () => [
      { name: " Renamed " },
      { name: "x".repeat(61) },
      {},
    ]),
    write("DELETE /api/rmhcharacters/parties/$id", paths(""), () => [""]),
    write(
      "PUT /api/rmhcharacters/parties/$id/character",
      paths("/character"),
      (world) => [
        ...["c-second", "c-pf", "c-other", "none"].map((name) => ({
          characterId: at(world, name),
        })),
        { characterId: "" },
      ],
    ),
    {
      endpoint: "POST /api/rmhcharacters/parties/$id/code",
      paths: paths("/code"),
      bodies: [""],
      before: putBack,
      rows,
      // The new code differs between two calls.
      unstable: ["inviteCode"],
    },
    write("POST /api/rmhcharacters/parties/$id/leave", paths("/leave"), () => [
      "",
    ]),
    write(
      "DELETE /api/rmhcharacters/parties/$id/members/$userId",
      (world) =>
        ["mine", "theirs"].flatMap((party) =>
          [world.ids.other, world.ids.member, "none"].map(
            (user) =>
              `/api/rmhcharacters/parties/${at(world, party)}/members/${user}`,
          ),
        ),
      () => [""],
    ),
    write(
      "PUT /api/rmhcharacters/parties/$id/order",
      paths("/order"),
      (world) => {
        const member = {
          id: "m",
          kind: "member",
          userId: world.ids.other,
          value: 4,
        };
        const extra = { id: "e", kind: "extra", name: " Orc ", value: 999 };
        return [
          { op: "advance", version: 2 },
          { op: "advance", version: 0 },
          { op: "set", version: 2, initiative: [extra, member], turnIndex: 1 },
          { op: "set", version: 2, initiative: [], turnIndex: 0 },
          { op: "set", version: 2, initiative: [extra, extra], turnIndex: 0 },
          { op: "set", version: 2, initiative: [member], turnIndex: 1 },
          {
            op: "set",
            version: 2,
            initiative: [{ ...member, userId: "none" }],
            turnIndex: 0,
          },
          {
            op: "set",
            version: 2,
            initiative: [{ ...extra, value: 1000 }],
            turnIndex: 0,
          },
          { op: "other", version: 2 },
          {},
        ];
      },
    ),
    {
      endpoint: "GET /api/rmhcharacters/parties/$id/rolls",
      before: putBack,
      paths: (world) => [
        ...paths("/rolls")(world),
        ...[
          `${Date.UTC(2026, 0, 8)}_${at(world, "roll30")}`,
          "0000000000_a",
          "1_a",
          "x",
          "",
        ].map(
          (after) =>
            `/api/rmhcharacters/parties/${at(world, "mine")}/rolls?after=${after}`,
        ),
      ],
    },
    write(
      "PUT /api/rmhcharacters/parties/$id/sharing",
      paths("/sharing"),
      () => [{ sheetShared: true }, { sheetShared: "yes" }, {}],
    ),
    {
      endpoint: "GET /api/rmhcharacters/party-join",
      before: putBack,
      paths: (world) =>
        [code(world, "mine"), code(world, "none"), "short", "bad code!", ""]
          .map((value) => `/api/rmhcharacters/party-join?code=${value}`)
          .concat("/api/rmhcharacters/party-join"),
    },
    write(
      "POST /api/rmhcharacters/party-join",
      () => ["/api/rmhcharacters/party-join"],
      (world) => {
        const join = (party: string, character: string) => ({
          code: code(world, party),
          characterId: at(world, character),
          sheetShared: true,
        });
        return [
          join("admins", "c-member"),
          join("admins", "c-pf"),
          join("admins", "c-other"),
          join("theirs", "c-member"),
          join("none", "c-member"),
          {},
        ];
      },
    ),
  ],
};
