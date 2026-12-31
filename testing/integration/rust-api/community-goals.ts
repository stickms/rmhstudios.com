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
  ],
};
