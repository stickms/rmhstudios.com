// Queues against both hubs: a lone player, a party as one entry, and matches in a game of each side.
import { compare, db, seedPeople, sleep, type Client, type Connect } from "./harness";
import { plain } from "./plain";

async function seed() {
  await seedPeople();
  await db.query(`insert into "follow" (id, "followerId", "followingId") values ('f1','bob','alice')`);
  await db.query(
    `insert into "elo_rating" (id, "userId", game, rating, "updatedAt") values ('r1','carol','holdem',1900,now())`,
  );
}

async function play(connect: Connect) {
  const c: Record<string, Client> = {};
  for (const name of ["alice", "bob", "carol", "dave"]) c[name] = await connect(name);
  const say = async (who: string, event: string, data?: unknown) => {
    await c[who]!.emit(event, data);
    await sleep(150);
  };
  await say("alice", "queue:join", { game: "rmhbox" });
  await say("carol", "queue:peek", { game: "holdem" });
  await say("alice", "party:create");
  await say("alice", "party:invite", { userId: "bob" });
  await sleep(200);
  const { partyId } = c.bob!.heard.find(([e]) => e === "party:invited")![1] as { partyId: string };
  await say("bob", "party:accept", { partyId });
  // Too far apart in rating to meet at once.
  await say("carol", "queue:join", { game: "holdem" });
  await say("alice", "queue:join", { game: "holdem" });
  await say("dave", "queue:peek", { game: "holdem" });
  await sleep(2_500);
  await say("carol", "queue:leave");
  await say("dave", "queue:join", { game: "holdem" });
  await sleep(2_600);
  await say("alice", "queue:join", { game: "globeset" });
  await say("carol", "queue:join", { game: "globeset" });
  await sleep(2_600);
  // Only the states that the joins answer with, and the matches: ticks fall where they fall.
  return Object.fromEntries(
    Object.entries(c).map(([name, x]) => [
      name,
      x.heard
        .filter(([e]) => e.startsWith("queue:"))
        .map((h) => h.slice(0, 2))
        .filter((h, i, all) => JSON.stringify(h) !== JSON.stringify(all[i - 1])),
    ]),
  );
}

void compare("matchmaking", seed, play, plain);
