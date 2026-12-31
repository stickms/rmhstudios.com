/** RMH Study on both hubs: a room, a shared timer, chat, tasks, moderation, a quiz, and the rows a skip leaves. */
import { compare, db, seedPeople, sleep } from "./harness";

async function seed(): Promise<void> {
  await seedPeople();
  await db.query(
    `insert into "flashcard_deck" (id, "userId", title, "updatedAt") values ('deck', 'alice', 'Capitals', now())`,
  );
  for (const [i, back] of ["one", "two", "three", "four", "five"].entries()) {
    await db.query(
      `insert into "flashcard" (id, "deckId", front, back, position) values ($1, 'deck', $1, $2, $3)`,
      [`card${i}`, back, i],
    );
  }
}

const VOLATILE = new Set([
  "timestamp",
  "createdAt",
  "bannedAt",
  "deadline",
  "prompt",
  "options",
  "answerIndex",
  "counts",
]);
const normal = (value: unknown): unknown => {
  let code = "";
  const ids = new Map<string, string>();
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
    if (typeof v === "string" && /^st_[0-9a-z]+$/.test(v)) {
      if (!ids.has(v)) ids.set(v, `id${ids.size}`);
      return ids.get(v);
    }
    return v;
  });
  return JSON.parse(code ? text.replaceAll(code, "CODE") : text);
};

await compare(
  "rmhstudy",
  seed,
  async (connect) => {
    const [alice, bob, nobody] = [
      await connect("alice"),
      await connect("bob"),
      await connect(null),
    ];
    await nobody.emit("rmhstudy:room:create", {});
    await alice.emit("rmhstudy:room:create", {
      isPublic: true,
      settings: { sessionsBeforeLongBreak: 2 },
    });
    const roomCode = (
      alice.heard.find(([e]) => e === "rmhstudy:room:state")![1] as {
        roomCode: string;
      }
    ).roomCode;
    const at = { roomCode };
    await bob.emit("rmhstudy:room:join", { ...at, timeZone: "Europe/Paris" });
    await bob.emit("rmhstudy:room:browse");
    await bob.emit("rmhstudy:room:chat", { ...at, message: " <hi> " });
    await sleep(600);
    const chat = bob.heard.find(([e]) => e === "rmhstudy:room:chat")![1] as {
      id: string;
    };
    await alice.emit("rmhstudy:chat:react", {
      messageId: chat.id,
      emoji: "🔥",
    });
    await alice.emit("rmhstudy:chat:react", { messageId: chat.id, emoji: "x" });
    await bob.emit("rmhstudy:task:add", { ...at, text: "read" });
    const list = bob.heard
      .filter(([e]) => e === "rmhstudy:task:list")
      .at(-1)![1] as { tasks: { id: string }[] };
    await bob.emit("rmhstudy:task:toggle", {
      ...at,
      taskId: list.tasks[0]!.id,
    });
    await bob.emit("rmhstudy:room:status", { ...at, status: "studying" });
    await bob.emit("rmhstudy:timer:start", at);
    await bob.emit("rmhstudy:quiz:start", { deckId: "deck", count: 5 });
    await alice.emit("rmhstudy:quiz:start", { deckId: "deck", count: 5 });
    await alice.emit("rmhstudy:quiz:start", {
      deckId: "deck",
      count: 5,
      confirmPrivate: true,
    });
    await sleep(200);
    await bob.emit("rmhstudy:quiz:answer", { choice: 9 });
    await alice.emit("rmhstudy:quiz:stop");
    await alice.emit("rmhstudy:timer:start", at);
    await alice.emit("rmhstudy:timer:pause", at);
    await alice.emit("rmhstudy:timer:skip", at);
    await sleep(400);
    await alice.emit("rmhstudy:timer:skip", at);
    await sleep(400);
    await alice.emit("rmhstudy:timer:reset", at);
    await alice.emit("rmhstudy:room:ban", {
      targetUserId: "bob",
      reason: "noise",
    });
    await bob.emit("rmhstudy:room:join", at);
    await alice.emit("rmhstudy:room:unban", { targetUserId: "bob" });
    await bob.emit("rmhstudy:room:join", at);
    await alice.emit("rmhstudy:room:leave", at);
    await sleep(500);
    const rows = async (sql: string) => (await db.query(sql)).rows;
    return {
      heard: [alice.heard, bob.heard, nobody.heard],
      profiles: await rows(
        `select "userId", "totalFocusTimeMs", "sessionsCompleted", "currentStreak", "longestStreak", "timeZone" from "rmhstudy_profile" order by 1`,
      ),
      sessions: await rows(
        `select "userId", "focusTimeMs", "breakTimeMs" > 0 as broke, "sessionsInRun" from "rmhstudy_session" order by 1`,
      ),
      xp: await rows(
        `select "userId", xp, coins from "user_profile" order by 1`,
      ),
      season: await rows(
        `select "userId", "seasonId", "seasonXp" from "user_season_progress" order by 1`,
      ),
    };
  },
  normal,
);
