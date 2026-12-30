import type { Domain } from "./cases";
import { ago, put } from "./put";

const day = (n: number) => ago(n).toISOString().slice(0, 10);

export const today: Domain = {
  name: "today",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const updatedAt = new Date();
    // Yesterday, a gap that two freezes bridge, one they do not, and today.
    await put(world, "streak", [
      { userId: member, kind: "daily", current: 4, lastDay: day(1), updatedAt },
      {
        userId: other,
        kind: "daily",
        current: 4,
        lastDay: day(3),
        freezeTokens: 2,
        updatedAt,
      },
      {
        userId: admin,
        kind: "daily",
        current: 4,
        lastDay: day(4),
        freezeTokens: 2,
        updatedAt,
      },
      { userId: banned, kind: "daily", current: 4, lastDay: day(0), updatedAt },
    ]);
    await put(world, "daily_wheel_spin", [
      {
        id: `${member}-spin`,
        userId: member,
        dateKey: day(0),
        reward: 1,
        segment: 1,
      },
    ]);
    await put(
      world,
      "daily_puzzle_score",
      ["alibi", "globeset", "other"].map((gameMode) => ({
        id: `${member}-${gameMode}`,
        userId: member,
        gameMode,
        dateKey: day(0),
      })),
    );
    await put(
      world,
      "user_quest",
      [
        ["d.post", true, false],
        ["d.like", true, true],
        ["d.game", false, false],
        ["gone", true, false],
      ].map(([questId, completed, claimed]) => ({
        id: `${member}-today-${questId}`,
        userId: member,
        questId,
        periodKey: day(0),
        completed,
        claimed,
      })),
    );
    return {};
  },
  cases: [{ endpoint: "GET /api/today", paths: ["/api/today"] }],
};
