/** RMH Type on both hubs: a room and a one-round race, a solo run that is ranked, the leaderboard and the rows. */
import { compare, db, seedPeople, sleep, type Client } from "./harness";

const VOLATILE = new Set([
  "timestamp",
  "createdAt",
  "bannedAt",
  "kickAt",
  "passage",
  "passageId",
  "text",
  "timeMs",
  "finishTime",
  "wpm",
  "avgWpm",
  "bestWpm",
  "bestWpmAccuracy",
  "leaderboardScore",
  "charsTyped",
  "totalChars",
  "score",
  "roundScore",
  "totalScore",
]);
const normal = (value: unknown): unknown => {
  let code = "";
  const text = JSON.stringify(value, (key, v) => {
    // Node's connection-state recovery puts an offset after what an event carries.
    if (
      Array.isArray(v) &&
      v.length === 3 &&
      typeof v[0] === "string" &&
      v[0].includes(":")
    )
      return v.slice(0, 2);
    if (key === "roomCode" && typeof v === "string") code ||= v;
    if (VOLATILE.has(key)) return 0;
    if (key === "id" && typeof v === "string" && /^\d+-/.test(v)) return "line";
    return v;
  });
  return JSON.parse(code ? text.replaceAll(code, "CODE") : text);
};

const last = (client: Client, event: string) =>
  client.heard.filter(([e]) => e === event).at(-1)?.[1] as never;

/** A curve at four characters a quarter second, which is 192 words a minute. */
const curve = (length: number) =>
  Array.from({ length: Math.ceil(length / 4) }, (_, i) =>
    Math.min(length, (i + 1) * 4),
  );

async function type(
  client: Client,
  event: string,
  length: number,
): Promise<void> {
  const samples = curve(length);
  await sleep(samples.length * 250);
  await client.emit(event, { position: length, errors: 0, samples });
}

async function seed(): Promise<void> {
  await seedPeople();
  // A match has no member to go with.
  await db.query(`truncate "rmhtype_match" cascade`);
}

await compare(
  "rmhtype",
  seed,
  async (connect) => {
    const [alice, bob] = [await connect("alice"), await connect("bob")];
    await alice.emit("rmhtype:room:create", {
      settings: {
        isPublic: true,
        rounds: 1,
        difficulty: "easy",
        passageLength: "short",
      },
    });
    const roomCode = (last(alice, "rmhtype:room:created") as { roomId: string })
      .roomId;
    await bob.emit("rmhtype:room:browse");
    await bob.emit("rmhtype:room:join", { roomCode: "NOPE" });
    await bob.emit("rmhtype:room:join", { roomCode });
    await bob.emit("rmhtype:room:ready");
    await bob.emit("rmhtype:room:chat", { message: " <hi> " });
    await bob.emit("rmhtype:game:start");
    await alice.emit("rmhtype:game:start");
    await sleep(5_200);
    const race = (last(alice, "rmhtype:game:passage") as { text: string }).text
      .length;
    await bob.emit("rmhtype:game:finish", { position: 1 });
    await type(alice, "rmhtype:game:finish", race);
    await sleep(1_000);
    await alice.emit("rmhtype:solo:start", {
      difficulty: "easy",
      passageLength: "short",
    });
    await sleep(5_200);
    await type(
      alice,
      "rmhtype:solo:finish",
      (last(alice, "rmhtype:solo:started") as { passage: string }).passage
        .length,
    );
    await bob.emit("rmhtype:leaderboard:fetch", { difficulty: "easy" });
    await bob.emit("rmhtype:solo:start", { challengeId: "none" });
    await sleep(500);
    const rows = async (sql: string) => (await db.query(sql)).rows;
    return {
      // Progress goes by the clock, so how often it was heard is not compared.
      heard: [alice.heard, bob.heard].map((h) =>
        h.filter(([e]) => e !== "rmhtype:game:progress"),
      ),
      matches: await rows(
        `select difficulty, rounds, "playerCount", "isSolo", "winnerUserId" from "rmhtype_match" order by "isSolo"`,
      ),
      players: await rows(
        `select "userId", rank, accuracy, "wasWinner" from "rmhtype_match_player" order by 1, rank`,
      ),
      profiles: await rows(
        `select "userId", "totalGamesPlayed", "totalWins", "bestAccuracy", "totalCharsTyped" > 0 as typed, "currentStreak", "bestStreak" from "rmhtype_profile" order by 1`,
      ),
      ghosts: await rows(`select "userId" from "rmhtype_ghost" order by 1`),
      // One award in thirty seconds: the race's, not the solo run's.
      xp: await rows(`select "userId", xp from "user_profile" order by 1`),
      quests: await rows(
        `select "userId", "questId", progress, completed from "user_quest" order by 1, 2`,
      ),
    };
  },
  normal,
);
