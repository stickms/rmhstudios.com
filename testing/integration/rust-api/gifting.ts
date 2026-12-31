import type { Domain, World } from "./cases";
import { insert } from "./insert";
import { ago, people } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-g-${name}`;

const notes = (world: World) => {
  const { ids } = world;
  const tied = ago(3, "hour");
  const note = (
    name: string,
    fromId: string,
    toId: string,
    createdAt: Date,
  ) => ({
    id: id(world, name),
    fromId,
    toId,
    reason: `${name} "thanks" é 🐈`,
    createdAt,
  });
  return [
    ...Array.from({ length: 22 }, (_, i) =>
      note(`k${i}`, id(world, "giver"), ids.other, ago(1 + i, "day")),
    ),
    note("t1", id(world, "giver"), ids.other, tied),
    note("t2", id(world, "giver"), ids.other, tied),
    note("today", ids.member, id(world, "thanked"), ago(0)),
    note("mine", ids.member, ids.other, ago(40, "day")),
    note("to-me", ids.other, ids.member, ago(2, "day")),
    note("not-mine", id(world, "giver"), id(world, "thanked"), ago(2, "day")),
  ];
};

const birthdays = (world: World) => [
  {
    userId: world.ids.member,
    month: 3,
    day: 4,
    lastNotifiedYear: null,
    updatedAt: ago(1, "day"),
  },
  {
    userId: id(world, "leap"),
    month: 2,
    day: 29,
    lastNotifiedYear: null,
    updatedAt: ago(1, "day"),
  },
];

async function resetBirthdays(world: World) {
  await world.db.query('delete from user_birthday where "userId" = any($1)', [
    [...Object.values(world.ids), id(world, "leap")],
  ]);
  await insert(world.db, "user_birthday", birthdays(world));
}

const birthdayRows = (world: World) => [
  {
    text: 'select "userId", month, day, "lastNotifiedYear", "updatedAt" from user_birthday where "userId" = any($1) order by 1',
    values: [Object.values(world.ids)],
  },
];

const thanks = (world: World) => [
  {
    text: 'select "fromId", "toId", reason from kudos where "toId" = $1 and "createdAt" > now() - interval \'1 day\' order by 1',
    values: [id(world, "thanked")],
  },
  {
    text: `select "userId", "actorId", type, preview, link from notification where "entityType" = 'kudos' and "userId" = $1 order by 2`,
    values: [id(world, "thanked")],
  },
];

async function unthank(world: World) {
  await world.db.query('delete from kudos where "toId" = $1 and id <> $2', [id(world, "thanked"), id(world, "not-mine")]);
  await insert(world.db, "kudos", notes(world));
  await world.db.query(`delete from notification where "entityType" = 'kudos' and "userId" = $1`, [id(world, "thanked")]);
}

export const gifting: Domain = {
  name: "gifting",
  async seed(world) {
    const { db, ids } = world;
    await people(db, [
      { id: id(world, "giver"), name: "Giver", image: "/g.png" },
      { id: id(world, "thanked"), name: null },
      { id: id(world, "leap"), name: "Leap", handle: id(world, "Leap") },
      { id: id(world, "blocks"), name: "Blocks" },
    ]);
    await insert(db, "user_block", [
      {
        id: id(world, "b"),
        blockerId: id(world, "blocks"),
        blockedId: ids.member,
      },
    ]);
    await insert(db, "kudos", notes(world));
    await insert(db, "advent_claim", [
      {
        id: id(world, "a2"),
        userId: ids.member,
        year: new Date().getUTCFullYear(),
        door: 2,
        coins: 25,
      },
      {
        id: id(world, "a1"),
        userId: ids.member,
        year: new Date().getUTCFullYear(),
        door: 1,
        coins: 25,
      },
    ]);
    await resetBirthdays(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/birthday",
      paths: ["/api/birthday"],
      before: resetBirthdays,
    },
    {
      endpoint: "PUT /api/birthday",
      paths: ["/api/birthday"],
      bodies: [
        { month: 1, day: 1 },
        { month: 12, day: 31, other: 1 },
        { month: 2, day: 29 },
        { month: 2, day: 30 },
        { month: 4, day: 31 },
        { month: 13, day: 1 },
        { month: 1, day: 0 },
        { month: 1.5, day: 1 },
        { month: "1", day: 1 },
        {},
        "{",
      ],
      before: resetBirthdays,
      rows: birthdayRows,
    },
    {
      endpoint: "DELETE /api/birthday",
      paths: ["/api/birthday"],
      before: resetBirthdays,
      rows: birthdayRows,
    },
    {
      endpoint: "GET /api/birthday/next",
      paths: (world) => {
        const handle = id(world, "Leap");
        return [
          `/api/birthday/next?handle=${handle}`,
          `/api/birthday/next?handle=%20%40${handle.toUpperCase()}%20`,
          "/api/birthday/next?handle=nobody-at-all",
          "/api/birthday/next?handle=",
          "/api/birthday/next",
          `/api/birthday/next?handle=${"x".repeat(41)}`,
        ];
      },
      before: resetBirthdays,
    },
    {
      endpoint: "DELETE /api/kudos/$id",
      paths: (world) =>
        ["mine", "to-me", "not-mine", "nothing"].map(
          (name) => `/api/kudos/${id(world, name)}`,
        ),
      before: (world) => insert(world.db, "kudos", notes(world)),
      rows: (world) => [
        {
          text: "select id from kudos where id like $1 order by 1",
          values: [`${world.ids.member}-g-%`],
        },
      ],
    },
    {
      endpoint: "GET /api/profile/$id/kudos",
      paths: (world) => {
        const at = `/api/profile/${world.ids.other}/kudos`;
        return [
          at,
          `${at}?cursor=${id(world, "t2")}`,
          `${at}?cursor=${id(world, "k18")}`,
          // Of somebody else's list, and of none.
          `${at}?cursor=${id(world, "to-me")}`,
          `${at}?cursor=nothing`,
          `${at}?cursor=`,
          `${at}?cursor=${"x".repeat(65)}`,
          `/api/profile/${id(world, "thanked")}/kudos`,
          `/api/profile/${id(world, "blocks")}/kudos`,
          `/api/profile/${world.ids.member}/kudos`,
          "/api/profile/nothing/kudos",
        ];
      },
    },
    { endpoint: "GET /api/advent", paths: ["/api/advent"] },

    {
      endpoint: "POST /api/profile/$id/kudos",
      paths: (world) =>
        [id(world, "thanked"), id(world, "blocks"), world.ids.member, "nothing"].map((to) => `/api/profile/${to}/kudos`),
      bodies: [{ reason: "  Thank you é  " }, { reason: "👍".repeat(60) }, { reason: "  x  " }, { reason: "x".repeat(201) }, {}],
      before: unthank,
      rows: thanks,
    },
    {
      // Outside December 1 to 24 the calendar is shut, for one and for two at once.
      endpoint: "POST /api/advent",
      paths: ["/api/advent"],
      atOnce: true,
      rows: (world) => [
        { text: 'select "userId", year, door from advent_claim where "userId" = $1 order by 2, 3', values: [world.ids.member] },
        { text: `select "recipientId", amount from coin_transaction where "entityType" = 'advent' order by 1`, values: [] },
      ],
    },
  ],
};
