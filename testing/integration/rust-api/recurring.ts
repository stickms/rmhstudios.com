import type { Domain, World } from "./cases";
import { club, clubId, clubSlug } from "./club";
import { insert } from "./insert";

const id = (world: World, name: string) => clubId(world, `thread-${name}`);
const THREADS = ["weekly", "monthly", "paused"] as const;

async function reset(world: World) {
  const { db, ids } = world;
  const community = clubId(world, "recur");
  await db.query(
    `delete from community_recurring_thread where "communityId" = $1`,
    [community],
  );
  await db.query(`delete from community_mod_action where "communityId" = $1`, [
    community,
  ]);
  await insert(
    db,
    "community_recurring_thread",
    THREADS.map((name, i) => ({
      id: id(world, name),
      communityId: community,
      createdById: i ? ids.other : ids.member,
      title: `${name} ${"x".repeat(70)}`,
      body: "",
      cadence: name === "monthly" ? "monthly" : "weekly",
      weekday: 1,
      dayOfMonth: null,
      minuteOfDay: 9 * 60 + 5 * i,
      timeZone: "UTC",
      nextAt: `2099-01-0${3 - i}T00:00:00`,
      active: name !== "paused",
      pausedReason: name === "paused" ? "manual" : "unknown",
      updatedAt: "2026-01-01",
    })),
  );
}

const base = (world: World, name = "recur") =>
  `/api/communities/${clubSlug(world, name)}/recurring`;

export const recurring: Domain = {
  name: "recurring",
  async seed(world) {
    await club(world, "recur");
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/communities/$slug/recurring",
      paths: (world) => [
        base(world),
        base(world, "recurshut"),
        base(world, "none"),
      ],
    },
    {
      endpoint: "DELETE /api/communities/$slug/recurring/$id",
      paths: (world) =>
        [...THREADS, "none"].map((name) => `${base(world)}/${id(world, name)}`),
      before: reset,
      rows: (world) => [
        {
          text: `select id from community_recurring_thread where "communityId" = $1 order by id`,
          values: [clubId(world, "recur")],
        },
        {
          text: `select "actorId", action, "targetId", detail from community_mod_action
            where "communityId" = $1 order by id`,
          values: [clubId(world, "recur")],
        },
      ],
    },
  ],
};
