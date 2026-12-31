import type { Domain, World } from "./cases";
import { clubId } from "./club";
import { insert } from "./insert";

const goal = (world: World, name: string) => clubId(world, `goal-${name}`);
const NEW = "A new goal of the comparison";

async function reset({ db }: World) {
  await db.query(
    `delete from admin_audit_log where "targetId" in (select id from community_goal where title = $1)`,
    [NEW],
  );
  await db.query(`delete from community_goal where title = $1`, [NEW]);
}

const pot = (world: World) => goal(world, "pot");

/** A pot of 100 with 90 in it: ten more fill it. */
async function fill(world: World) {
  const { db, ids } = world;
  const id = pot(world);
  await db.query(`delete from community_goal where id = $1`, [id]);
  await db.query(`delete from coin_transaction where "entityType" = 'cgoal' and "entityId" = $1`, [id]);
  await db.query(`delete from notification where "entityType" = 'cgoal' and "entityId" = $1`, [id]);
  await db.query(`delete from admin_audit_log where "targetId" = $1`, [id]);
  await insert(db, "community_goal", [
    {
      id,
      title: "Pot",
      unlock: "A theme",
      targetCoins: 100,
      raisedCoins: 90,
      deadline: "2099-01-01",
      status: "OPEN",
      createdById: ids.admin,
      createdAt: "2000-01-01",
    },
  ]);
  await insert(db, "community_goal_pledge", [
    { id: 8_100_000, goalId: id, userId: ids.other, coins: 90 },
  ]);
  for (const [userId, coins] of [[ids.member, 50], [ids.other, 5], [ids.admin, 50]] as const) {
    await db.query(
      `insert into user_profile (id, "userId", coins, "updatedAt") values ($1, $2, $3, now())
        on conflict ("userId") do update set coins = $3`,
      [`${userId}-purse`, userId, coins],
    );
  }
}

const potRows = (world: World) => [
  { text: `select "raisedCoins", status from community_goal where id = $1`, values: [pot(world)] },
  {
    text: `select "userId", coins, "refundedAt" is not null as back from community_goal_pledge
      where "goalId" = $1 order by 1, 2`,
    values: [pot(world)],
  },
  { text: `select "userId", coins from user_profile where "userId" = any($1) order by 1`, values: [[world.ids.member, world.ids.other, world.ids.admin]] },
  {
    text: `select "senderId", "recipientId", amount, type, note, "idempotencyKey" ~ '^cgoal-' as keyed
      from coin_transaction where "entityType" = 'cgoal' and "entityId" = $1 order by amount, "recipientId"`,
    values: [pot(world)],
  },
  {
    text: `select "userId", type, preview, link from notification where "entityType" = 'cgoal' and "entityId" = $1 order by 1`,
    values: [pot(world)],
  },
  { text: `select "adminId", action, "targetType" from admin_audit_log where "targetId" = $1 order by 2`, values: [pot(world)] },
];

export const communityGoals: Domain = {
  name: "community-goals",
  async seed(world) {
    const { db, ids } = world;
    await insert(
      db,
      "community_goal",
      ["open", "funded", "refunded"].map((name, i) => ({
        id: goal(world, name),
        title: `Goal ${name}`,
        unlock: "A theme",
        targetCoins: 1000,
        raisedCoins: i * 500,
        deadline: "2099-01-01",
        status: name.toUpperCase(),
        createdById: ids.admin,
        createdAt: `2098-01-0${i + 1}T00:00:00`,
      })),
    );
    await insert(
      db,
      "community_goal_pledge",
      [
        ["open", ids.member, 5, null],
        ["open", ids.member, 7, null],
        ["open", ids.other, 9, null],
        ["refunded", ids.member, 11, "2026-01-01"],
      ].map(([name, userId, coins, refundedAt], i) => ({
        id: 8_000_000 + i,
        goalId: goal(world, name as string),
        userId,
        coins,
        refundedAt,
      })),
    );
    return {};
  },
  cases: [
    { endpoint: "GET /api/community-goals", paths: ["/api/community-goals"] },
    {
      endpoint: "POST /api/community-goals",
      paths: ["/api/community-goals"],
      bodies: () => {
        const deadline = new Date(Date.now() + 86_400_000).toISOString();
        const good = {
          title: ` ${NEW} `,
          unlock: "It",
          targetCoins: 100,
          deadline,
        };
        return [
          good,
          { ...good, description: " d " },
          { ...good, targetCoins: 99 },
          { ...good, targetCoins: 100.5 },
          { ...good, deadline: "2020-01-01T00:00:00Z" },
          { ...good, deadline: "2099-01-01T00:00:00Z" },
          { ...good, deadline: "tomorrow" },
          {},
        ];
      },
      before: reset,
      rows: () => [
        {
          text: `select title, description, unlock, "targetCoins", "raisedCoins", status, "createdById"
            from community_goal where title = $1`,
          values: [NEW],
        },
        {
          text: `select "adminId", action, "targetType", detail from admin_audit_log
            where "targetId" in (select id from community_goal where title = $1)`,
          values: [NEW],
        },
      ],
    },

    {
      endpoint: "POST /api/community-goals/$id/pledge",
      paths: (world) => [pot(world), goal(world, "funded"), "nothing"].map((id) => `/api/community-goals/${id}/pledge`),
      bodies: [{ coins: 5 }, { coins: 10 }, { coins: 11 }, { coins: 0 }, { coins: 1.5 }, {}],
      before: fill,
      rows: potRows,
    },
    {
      endpoint: "POST /api/community-goals/$id/pledge",
      paths: (world) => [`/api/community-goals/${pot(world)}/pledge`],
      bodies: [{ coins: 10 }],
      atOnce: true,
      readers: ["member"],
      before: fill,
      rows: potRows,
    },
    {
      endpoint: "POST /api/community-goals/$id/admin",
      paths: (world) => [pot(world), goal(world, "refunded"), "nothing"].map((id) => `/api/community-goals/${id}/admin`),
      bodies: [{ action: "cancel" }, { action: "fulfil" }, { action: "x" }, {}],
      before: fill,
      rows: potRows,
    },
    {
      endpoint: "POST /api/community-goals/$id/admin",
      paths: (world) => [`/api/community-goals/${pot(world)}/admin`],
      bodies: [{ action: "cancel" }],
      atOnce: true,
      readers: ["admin"],
      before: fill,
      rows: potRows,
    },
  ],
};
