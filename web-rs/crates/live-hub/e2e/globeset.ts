import { compare, db, seedPeople, sleep, type Client } from "./harness";
import { tidy } from "./tidy";

/** The first cards of a board that cancel out. */
function set(board: number[]): number[] {
  for (let mask = 1; mask < 1 << board.length; mask++) {
    const cards = board.filter((_, i) => mask & (1 << i));
    if (cards.reduce((a, b) => a ^ b, 0) === 0) return cards;
  }
  throw new Error("no set");
}

await compare("globeset", seedPeople, async (connect) => {
  const c: Record<string, Client> = { alice: await connect("alice"), bob: await connect("bob"), guest: await connect(null) };
  const say = (who: string, event: string, data?: unknown) =>
    data === undefined ? c[who].emit(`globeset:${event}`) : c[who].emit(`globeset:${event}`, data);
  await say("alice", "create", { goal: "sprint", sprintTarget: 5 });
  const { code } = c.alice.heard[0][1] as { code: string };
  await say("bob", "browse");
  await say("bob", "join", { code: "ZZZZ" });
  await say("bob", "join", { code: ` ${code.toLowerCase()} ` });
  await say("alice", "start");
  await say("bob", "settings", { isPublic: false });
  await say("alice", "settings", { isPublic: false });
  await say("guest", "quickplay");
  await say("guest", "leave", {});
  await say("bob", "ready", { ready: true });
  await say("bob", "ticket", { ticket: "a.b" });
  await say("alice", "start");
  await say("alice", "submit", { cards: [1] });
  await sleep(3_200);
  const board = () => (c.alice.heard.filter((e) => e[0] === "globeset:board").at(-1)![1] as { board: number[] }).board;
  const bobs = (c.bob.heard.find((e) => e[0] === "globeset:board")![1] as { board: number[] }).board;
  await say("alice", "submit", { cards: [bobs[0], bobs[0]] });
  await say("alice", "submit", { cards: [board()[0]] });
  for (let i = 0; i < 5; i++) await say("alice", "submit", { cards: set(board()) });
  await say("alice", "submit", { cards: [1] });
  await say("bob", "forfeit", {});
  await sleep(500);
  await say("alice", "rematch");
  await say("bob", "ready", null);
  await sleep(300);
  const rows = (await db.query(`select "userId", "racesPlayed", "racesWon", "setsFound", "bestRaceMs" is null as none from globeset_player order by 1`)).rows;
  // The deal is by chance, and standings tick by the clock.
  for (const x of Object.values(c)) {
    x.heard = x.heard.filter((e) => e[0] !== "globeset:standings");
  }
  return JSON.parse(
    JSON.stringify(tidy(c, rows))
      .replace(/"board":\[[\d,]*\]/g, '"board":0')
      .replace(/"(timeMs|finishedAtMs)":\d+/g, '"$1":1')
      .replace(/"drawIndex":\d+/g, '"drawIndex":1')
      .replace(/"cleared":[1-9]\d*/g, '"cleared":1')
      .replace(/Guest [A-Z2-9]{4}/g, "Guest"),
  );
});
