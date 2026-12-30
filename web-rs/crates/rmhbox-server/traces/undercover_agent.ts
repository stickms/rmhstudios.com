/** `npx tsx web-rs/crates/rmhbox-server/traces/undercover_agent.ts` */
import { UndercoverAgentMinigame } from "../../../../server/rmhbox/minigames/undercover-agent/handler";
import { record, type Game, type Plan } from "./drive";

/**
 * A refused clue or guess also carries zod's `issues`, which no client reads (the page shows `reason`) and which the
 * Rust server leaves out. They are dropped here so that the rest can be compared.
 */
class Recorded extends UndercoverAgentMinigame {
  constructor(context: Context) {
    super({
      ...context,
      sendToPlayer: (user: string, event: string, data: unknown) => {
        const { errors: _, ...rest } = data as Record<string, unknown>;
        context.sendToPlayer(user, event, rest);
      },
    });
  }
}

type Context = ConstructorParameters<typeof UndercoverAgentMinigame>[0];
type Tile = { position: number; word: string; type: string; state: string };

const TEAMS = ["red", "blue"] as const;
const BAD: unknown[] = [
  null,
  7,
  "x",
  [],
  {},
  { position: 25 },
  { position: -1 },
  { position: 1.5 },
];
const BAD_CLUES: unknown[] = [
  null,
  [],
  { word: "", number: 1 },
  { word: "two words", number: 1 },
  { word: "   ", number: 1 },
  { word: "x".repeat(31), number: 1 },
  { word: "\u{1F600}".repeat(31), number: 1 },
  { word: "fine", number: 10 },
  { word: "fine", number: -1 },
  { word: "fine", number: 1.5 },
  { word: "fine", number: "1" },
  { word: "fine" },
  { word: "a\u00a0b", number: 1 },
];
const CLUES = [
  "\u{1F600}".repeat(16),
  "ocean",
  " padded ",
  "Straße",
  "x",
  "telescope",
  "é",
  "abcdefghijklmnopqrstuvwxyzabcd",
  "\ufeffedge",
];

async function play(
  g: Game,
  players: string[],
  limit: number,
  forceAt: number | null,
  idle: boolean,
) {
  const h = g.handler;
  const host = players[0];
  const s = () => h.state;
  const anyone = () => g.pick([...players, "stranger"]);
  const gone = new Set<string>();
  await g.state(players[1]);
  let setup = 0;
  for (let n = 0; n < limit && !g.finished(); n++) {
    if (n === forceAt) {
      await g.op("forceEnd");
      break;
    }
    if (g.chance(0.02)) await g.op("pause", 200);
    if (h.isPhaseTimerPaused && g.chance(0.4))
      await g.op("resume", g.pick([100, 4000, 200000]));
    if (g.chance(0.025)) {
      const user = g.pick(players);
      gone.add(user);
      await g.member("disconnect", user);
      if (g.chance(0.5)) await g.wait(g.pick([3000, 11000]));
    }
    if (gone.size && g.chance(0.12)) {
      const user = g.pick([...gone]);
      gone.delete(user);
      await g.member("reconnect", user);
    }
    if (g.chance(0.02))
      await g.input(g.chance(0.6) ? host : anyone(), "TOGGLE_TURN_TIMER", {});
    if (g.chance(0.04)) await g.state(g.chance(0.2) ? null : anyone());
    if (g.chance(0.01)) await g.input(anyone(), "NONSENSE", {});
    const phase = s().phase;
    const team = s().teams[s().currentTeam];
    if (phase === "TEAM_SETUP") {
      setup++;
      const target = g.pick(players);
      if (setup > 9) {
        for (const user of [...gone]) {
          gone.delete(user);
          await g.member("reconnect", user);
        }
        for (const id of TEAMS) {
          const t = s().teams[id];
          const other = s().teams[id === "red" ? "blue" : "red"];
          if (!t.spymasterId || t.operativeIds.length === 0) {
            const from = other.operativeIds[other.operativeIds.length - 1];
            if (from)
              await g.input(host, "SWAP_PLAYER", {
                targetUserId: from,
                toTeam: id,
              });
          }
        }
        await g.input(host, "START_GAME", {});
        continue;
      }
      const act = g.pick([
        "SHUFFLE_TEAMS",
        "SWAP_PLAYER",
        "SET_ROLE",
        "START_GAME",
        "bad",
        "SWAP_PLAYER",
        "SET_ROLE",
      ]);
      const by = g.chance(0.5) ? host : g.chance(0.6) ? target : anyone();
      if (act === "SWAP_PLAYER")
        await g.input(by, act, { targetUserId: target, toTeam: g.pick(TEAMS) });
      else if (act === "SET_ROLE")
        await g.input(by, act, {
          targetUserId: target,
          role: g.pick(["spymaster", "operative"]),
        });
      else if (act === "bad")
        await g.input(
          host,
          g.pick(["SWAP_PLAYER", "SET_ROLE"]),
          g.pick([...BAD, { targetUserId: "", toTeam: "red" }]),
        );
      else
        await g.input(
          setup < 5 && act === "START_GAME" ? anyone() : by,
          act,
          {},
        );
    } else if (phase === "CLUE") {
      const spy = team.spymasterId;
      if (idle && g.chance(0.75)) await g.wait(121000);
      else if (g.chance(0.04)) {
        // The whole team whose turn it is goes, and later comes back.
        const all = [spy, ...team.operativeIds].filter(
          (id: string) => !gone.has(id),
        );
        for (const user of all) await g.member("disconnect", user);
        await g.wait(11000);
        await g.state(null);
        for (const user of all) await g.member("reconnect", user);
      } else if (g.chance(0.08))
        await g.input(spy, "GIVE_CLUE", g.pick(BAD_CLUES));
      else if (g.chance(0.05))
        await g.input(anyone(), "GIVE_CLUE", { word: "sly", number: 1 });
      else if (g.chance(0.051))
        await g.input(spy, "GIVE_CLUE", {
          word: g.pick(s().grid as Tile[]).word.toLowerCase(),
          number: 2,
        });
      else if (g.chance(0.052))
        await g.input(anyone(), "GUESS_TILE", { position: 3 });
      else if (g.chance(0.03)) await g.input(anyone(), "END_TURN", {});
      else if (g.chance(0.07)) await g.wait(g.pick([91000, 121000, 30000]));
      else
        await g.input(spy, "GIVE_CLUE", {
          word: g.pick(CLUES),
          number: g.pick([0, 1, 2, 3, 9, "unlimited"]),
        });
    } else if (phase === "GUESS") {
      const lone = team.operativeIds.every((id: string) => gone.has(id));
      const guesser =
        lone || team.operativeIds.length === 0
          ? team.spymasterId
          : g.pick(team.operativeIds as string[]);
      const hidden = (s().grid as Tile[]).filter((t) => t.state === "HIDDEN");
      const own = hidden.filter(
        (t) =>
          t.type === (s().currentTeam === "red" ? "RED_AGENT" : "BLUE_AGENT"),
      );
      const tile = g.chance(0.6) && own.length ? g.pick(own) : g.pick(hidden);
      if (g.chance(0.2))
        await g.input(g.chance(0.8) ? guesser : anyone(), "HIGHLIGHT_TILE", {
          position: tile.position,
          highlighted: g.chance(0.7),
        });
      else if (g.chance(0.05))
        await g.input(
          guesser,
          g.pick(["GUESS_TILE", "HIGHLIGHT_TILE"]),
          g.pick(BAD),
        );
      else if (g.chance(0.041))
        await g.input(anyone(), "GUESS_TILE", { position: tile.position });
      else if (g.chance(0.04)) {
        const shown = (s().grid as Tile[]).find((t) => t.state === "REVEALED");
        if (shown)
          await g.input(guesser, "GUESS_TILE", { position: shown.position });
      } else if (g.chance(0.1))
        await g.input(g.chance(0.8) ? guesser : anyone(), "END_TURN", {});
      else if (g.chance(0.051)) await g.wait(g.pick([121000, 60000]));
      else if (g.chance(0.03))
        await g.input(guesser, "GIVE_CLUE", { word: "late", number: 1 });
      else await g.input(guesser, "GUESS_TILE", { position: tile.position });
    } else if (phase === "BOARD_REVEAL") {
      await g.state(anyone());
      await g.input(players[1], "CONTINUE_BOARD_REVEAL", {});
      await g.input(host, "GUESS_TILE", { position: 0 });
      await g.input(host, "CONTINUE_BOARD_REVEAL", {});
    } else {
      if (g.chance(0.2))
        await g.input(
          anyone(),
          g.pick(["END_TURN", "GIVE_CLUE", "START_GAME"]),
          {},
        );
      await g.wait(g.pick([1000, 3000]));
    }
    if (h.isPhaseTimerPaused && g.chance(0.15)) await g.op("resume");
  }
  if (h.isPhaseTimerPaused) await g.op("resume");
  await g.state(host);
  await g.state(players[2]);
  await g.state(null);
  await g.results();
}

const plan = (
  seed: number,
  count: number,
  settings: Record<string, boolean | number | string> = {},
  limit = 60,
  forceAt: number | null = null,
  idle = false,
): Plan => {
  const players = ["ana", "bo", "cy", "dee", "eli", "fay", "gus", "hal"].slice(
    0,
    count,
  );
  return {
    game: "undercover-agent",
    Handler: Recorded,
    players,
    settings,
    seed,
    play: (g) => play(g, players, limit, forceAt, idle),
  };
};

void record("undercover_agent", [
  plan(1, 4),
  plan(2, 6),
  plan(3, 5, { turnTimers: false }),
  plan(4, 4, { enableAssassin: false, maxPasses: 2 }, 60, null, true),
  plan(5, 8, { spymasterTimeout: 30, operativeTimeout: 45 }),
  plan(6, 4, {}, 40, 6),
  plan(7, 6, {}, 60, 30),
  plan(8, 4),
  plan(9, 7),
  plan(10, 5, { enableAssassin: false }),
]);
