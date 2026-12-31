/** The writes of the arcade that pay coins, tell a member or count what one did. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const today = () => new Date().toISOString().slice(0, 10);
const ago = (days: number) => new Date(Date.now() - days * 86_400_000);
const readers = ({ ids }: World) => [
  ids.member,
  ids.other,
  ids.admin,
  ids.banned,
];
const ALL = "arcade-wired";

/** What a write of this file may leave for a reader, taken away again, and their purse filled. */
async function reset(world: World) {
  const { db } = world;
  const who = [readers(world)];
  await db.query(
    `delete from coin_transaction where ("recipientId" = any($1) or "senderId" = any($1))
    and "entityType" in ('streak', 'streak-freeze', 'wheel', 'quest', 'arcade', 'battlepass')`,
    who,
  );
  await db.query(`delete from user_quest where "userId" = any($1)`, who);
  await db.query(`delete from user_achievement where "userId" = any($1)`, who);
  await db.query(
    `delete from user_season_progress where "userId" = any($1)`,
    who,
  );
  await db.query(
    `delete from notification where "userId" = any($1) and type = 'SYSTEM'`,
    who,
  );
  await db.query(`delete from daily_wheel_spin where "userId" = any($1)`, who);
  await db.query(`delete from streak where "userId" = any($1)`, who);
  await db.query(
    `update user_profile set coins = 1000, xp = 0 where "userId" = any($1)`,
    who,
  );
}

/** Every row the writes that pay may have touched, without ids and clocks. */
const paid = (world: World) => {
  const values = [readers(world)];
  return [
    `select "userId", coins::text, xp from user_profile where "userId" = any($1) order by 1`,
    `select "senderId", "recipientId", amount::text, type::text, "entityType", note from coin_transaction
       where "recipientId" = any($1) or "senderId" = any($1) order by 1, 2, 3, 4, 5, 6`,
    `select "userId", kind, current, longest, "totalDays", "freezeTokens", "lastDay" from streak
       where "userId" = any($1) order by 1, 2`,
    `select "userId", "questId", "periodKey", progress, completed, claimed from user_quest
       where "userId" = any($1) order by 1, 2, 3`,
    `select "userId", "achievementId", progress, "unlockedAt" is null from user_achievement
       where "userId" = any($1) order by 1, 2`,
    `select "userId", "seasonId", "seasonXp", premium, "claimedFree"::text, "claimedPaid"::text
       from user_season_progress where "userId" = any($1) order by 1, 2`,
    `select "userId", "itemId", kind::text from user_inventory where "userId" = any($1) order by 1, 2`,
    `select "userId", reward > 0 from daily_wheel_spin where "userId" = any($1) order by 1`,
    `select "userId", type::text, "entityType", preview, link from notification
       where "userId" = any($1) order by 1, 2, 3, 4`,
  ].map((text) => ({ text, values }));
};

const season = () => {
  const epoch = Date.parse("2026-07-07T00:00:00.000Z");
  return `S${Math.floor((Date.now() - epoch) / (56 * 86_400_000)) + 1}`;
};

const streaks: Case[] = [
  {
    endpoint: "POST /api/streak",
    paths: ["/api/streak"],
    async before(world) {
      await reset(world);
      const { ids, db } = world;
      for (const [userId, days, freezeTokens] of [
        [ids.member, 2, 1],
        [ids.other, 9, 0],
        [ids.admin, 0, 0],
      ] as const)
        await insert(db, "streak", [
          {
            userId,
            kind: "daily",
            current: 6,
            longest: 30,
            totalDays: 50,
            freezeTokens,
            lastDay: ago(days).toISOString().slice(0, 10),
            updatedAt: ago(days).toISOString(),
          },
        ]);
    },
    rows: paid,
  },
  {
    endpoint: "POST /api/streak/freeze",
    paths: ["/api/streak/freeze"],
    async before(world) {
      await reset(world);
      const { ids, db } = world;
      // One at the most, one too poor, one with no streak.
      await insert(db, "streak", [
        {
          userId: ids.admin,
          kind: "daily",
          freezeTokens: 3,
          updatedAt: ago(1).toISOString(),
        },
      ]);
      await db.query(
        `update user_profile set coins = 149 where "userId" = $1`,
        [ids.other],
      );
    },
    rows: paid,
  },
];

const claims: Case[] = [
  {
    // The place on the wheel is chance, so only that there was one spin is compared.
    endpoint: "POST /api/wheel/spin",
    paths: ["/api/wheel/spin"],
    async before(world) {
      await reset(world);
      await insert(world.db, "daily_wheel_spin", [
        {
          id: `${ALL}-wheel`,
          userId: world.ids.other,
          dateKey: today(),
          reward: 5,
          segment: 0,
        },
      ]);
    },
    unstable: ["segment", "reward", "newBalance"],
    rows: (world) =>
      paid(world).filter(
        ({ text }) => !/from (user_profile|coin_transaction) /.test(text),
      ),
  },
  {
    endpoint: "POST /api/quests/$id/claim",
    paths: ["daily_checkin", "nothing"].map((id) => `/api/quests/${id}/claim`),
    async before(world) {
      await reset(world);
      for (const [userId, completed] of [
        [world.ids.member, true],
        [world.ids.other, false],
      ] as const)
        await insert(world.db, "user_quest", [
          {
            id: `${userId}-wired`,
            userId,
            questId: "daily_checkin",
            periodKey: today(),
            progress: 1,
            completed,
          },
        ]);
    },
    rows: paid,
  },
  {
    endpoint: "POST /api/arcade/claim",
    paths: ["/api/arcade/claim"],
    bodies: [
      { challengeId: `a.${today()}.nothing.score` },
      { challengeId: "" },
      {},
      "",
      "x",
    ],
    before: reset,
    rows: paid,
  },
  {
    endpoint: "POST /api/battlepass/claim",
    paths: ["/api/battlepass/claim"],
    bodies: [
      ...[1, 2, 3, 5, 10, 30].flatMap((tier) =>
        ["free", "paid"].map((track) => ({ tier, track })),
      ),
      { tier: 100, track: "free" },
      { tier: 0, track: "free" },
      { tier: 1.5, track: "free" },
      { tier: 1, track: "gold" },
      {},
    ],
    async before(world) {
      await reset(world);
      for (const [userId, premium, claimedFree] of [
        [world.ids.member, true, [2]],
        [world.ids.other, false, []],
      ] as const)
        await insert(world.db, "user_season_progress", [
          {
            id: `${userId}-wired`,
            userId,
            seasonId: season(),
            seasonXp: 100_000,
            premium,
            claimedFree,
            claimedPaid: "[]",
            updatedAt: ago(1).toISOString(),
          },
        ]);
    },
    rows: paid,
  },
  {
    endpoint: "POST /api/battlepass/unlock",
    paths: ["/api/battlepass/unlock"],
    async before(world) {
      await reset(world);
      await world.db.query(
        `update user_profile set coins = 100000 where "userId" = $1`,
        [world.ids.member],
      );
      await world.db.query(
        `update user_profile set coins = 1 where "userId" = $1`,
        [world.ids.other],
      );
      await insert(world.db, "user_season_progress", [
        {
          id: `${ALL}-premium`,
          userId: world.ids.admin,
          seasonId: season(),
          premium: true,
          updatedAt: ago(1).toISOString(),
        },
      ]);
    },
    rows: paid,
  },
];

const challenges = (world: World) => [
  {
    text: `select game, "challengerId", "opponentId", status, "winnerId", "resolvedAt" is null
      from ranked_challenge where "challengerId" = any($1) and game = 'signal-forge' order by 1, 2, 3, 4`,
    values: [readers(world)],
  },
  ...["elo_rating", "ranked_season_rating"].map((table) => ({
    text: `select "userId", rating, wins, losses, draws from ${table}
      where "userId" = any($1) and game = 'signal-forge' order by 1`,
    values: [readers(world)],
  })),
  ...paid(world),
];

async function resetRanked(world: World) {
  await reset(world);
  const { db, ids } = world;
  for (const table of [
    "ranked_challenge",
    "elo_rating",
    "ranked_season_rating",
  ])
    await db.query(`delete from ${table} where game = 'signal-forge'`);
  await insert(
    db,
    "ranked_challenge",
    [
      ["pending", ids.other, ids.member],
      ["accepted", ids.member, ids.admin],
      ["declined", ids.admin, ids.other],
    ].map(([status, challengerId, opponentId]) => ({
      id: `${ALL}-${status}`,
      game: "signal-forge",
      challengerId,
      opponentId,
      status,
    })),
  );
}

const ranked: Case[] = [
  {
    endpoint: "POST /api/ranked",
    paths: ["/api/ranked"],
    bodies: ({ ids }) => [
      { game: "signal-forge", opponent: ids.admin },
      { game: "signal-forge", opponent: ids.other },
      { game: "signal-forge", opponent: ids.member },
      { game: "signal-forge", opponent: "nobody-there" },
      { game: "chess", opponent: ids.other },
      {},
      "",
    ],
    before: resetRanked,
    unstable: ["id"],
    rows: challenges,
  },
  {
    endpoint: "POST /api/ranked/challenge/$id",
    paths: ["pending", "accepted", "declined", "nothing"].map(
      (id) => `/api/ranked/challenge/${ALL}-${id}`,
    ),
    bodies: [
      { action: "accept" },
      { action: "decline" },
      { action: "report", result: "win" },
      { action: "report", result: "loss" },
      { action: "report", result: "draw" },
      { action: "report" },
      {},
    ],
    before: resetRanked,
    rows: challenges,
  },
];

const comments: Case[] = [
  {
    endpoint: "POST /api/slice-it/songs/$id/comments",
    paths: ["public", "private", "nothing"].map(
      (id) => `/api/slice-it/songs/${ALL}-${id}/comments`,
    ),
    bodies: [
      { content: '  at 1:02.5, "that drop" 🎵  ' },
      { content: "see 99:59 and 0:10.1234" },
      { content: "   " },
      { content: "x".repeat(2001) },
      {},
    ],
    async before({ db, ids }) {
      await db.query(
        `delete from "SongComment" where "songId" like '${ALL}-%'`,
      );
      await db.query(
        `delete from notification where "entityType" = 'song' and "entityId" like '${ALL}-%'`,
      );
      await db.query(`delete from "Song" where id like '${ALL}-%'`);
      await insert(
        db,
        "Song",
        [true, false].map((isPublic) => ({
          id: `${ALL}-${isPublic ? "public" : "private"}`,
          title: 'A & B / "C"',
          artist: "D",
          audioPath: "nothing.mp3",
          duration: 180,
          isPublic,
          uploadedBy: ids.admin,
          updatedAt: ago(1).toISOString(),
        })),
      );
    },
    unstable: ["id", "createdAt"],
    rows: ({ ids }) => [
      {
        text: `select "songId", "userId", content, "atSeconds" from "SongComment" where "songId" like '${ALL}-%' order by 1, 2, 3`,
      },
      {
        text: `select "userId", "actorId", type::text, "entityId", preview, link from notification
          where "userId" = $1 and "entityType" = 'song' order by 1, 2, 3, 4`,
        values: [ids.admin],
      },
    ],
  },
];

const RUN_TABLES = [
  "game_stat",
  "synapse_storm_player",
  "NeonDriftwayPlayer",
  "VoidBreakerPlayer",
  "game_personal_best",
];

async function resetRuns(world: World) {
  await reset(world);
  for (const table of RUN_TABLES)
    await world.db.query(`delete from "${table}" where "userId" = any($1)`, [
      readers(world),
    ]);
}

const runs = (world: World) => {
  const values = [readers(world)];
  return [
    {
      text: `select "gameId", "userId", username, score, progress, plays, meta::text from game_stat
        where "userId" = any($1) order by 1, 2`,
      values,
    },
    {
      text: `select "userId", "highScore" from synapse_storm_player where "userId" = any($1) order by 1`,
      values,
    },
    {
      text: `select "userId", "highScore" from "NeonDriftwayPlayer" where "userId" = any($1) order by 1`,
      values,
    },
    {
      text: `select "userId", "highScore" from "VoidBreakerPlayer" where "userId" = any($1) order by 1`,
      values,
    },
    {
      text: `select "userId", "gameId", score, previous, progress from game_personal_best
        where "userId" = any($1) order by 1, 2, 3`,
      values,
    },
    ...paid(world),
  ];
};

const scores: Case[] = [
  {
    endpoint: "POST /api/games/$id/score",
    paths: ["lights-out", "nothing"].map((id) => `/api/games/${id}/score`),
    bodies: [
      {
        score: 10,
        progress: 2,
        durationMs: 60_000,
        username: " A <b> ",
        meta: { a: 1.5 },
      },
      { score: -1 },
      { score: 1e12 },
      { score: 10, meta: { a: "x" } },
      {},
      "",
    ],
    before: resetRuns,
    rows: runs,
  },
  {
    endpoint: "POST /api/games/synapse-storm/score",
    paths: ["/api/games/synapse-storm/score"],
    bodies: [
      {
        score: 500,
        puzzlesSolved: 5,
        maxCombo: 3,
        peakDifficulty: 1.6,
        totalTime: 120.5,
      },
      {
        score: 500,
        puzzlesSolved: 0,
        maxCombo: 0,
        peakDifficulty: 1,
        totalTime: 10,
      },
      {
        score: 500,
        puzzlesSolved: 2,
        maxCombo: 3,
        peakDifficulty: 1,
        totalTime: 10,
      },
      {
        score: 500,
        puzzlesSolved: 5,
        maxCombo: 3,
        peakDifficulty: 1,
        totalTime: 120,
        extra: 1,
      },
    ],
    before: resetRuns,
    rows: runs,
  },
  ...["neon-driftway", "void-breaker"].map((game) => ({
    endpoint: `POST /api/${game}/score`,
    paths: [`/api/${game}/score`],
    bodies: [
      {
        score: 900,
        distance: 40,
        wave: 3,
        timeMs: 90_000,
        level: 2,
        username: "Runner",
      },
      { score: 900, distance: "far", wave: null, username: 7 },
      { score: -5 },
      { score: "900" },
      {},
    ],
    before: resetRuns,
    rows: runs,
  })),
];

export const arcadeWired: Domain = {
  name: "arcade_wired",
  cases: [...streaks, ...claims, ...ranked, ...comments, ...scores],
};
