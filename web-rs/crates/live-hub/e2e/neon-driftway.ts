import { compare, seedPeople, sleep, type Client } from "./harness";
import { tidy } from "./tidy";

await compare("neon-driftway", seedPeople, async (connect) => {
  const c: Record<string, Client> = {};
  for (let i = 0; i < 7; i++) c[`g${i}`] = await connect(null);
  const say = (who: string, event: string, data = {}) => c[who].emit(`ndw:${event}`, { roomId: "r_1!", ...data });
  for (let i = 0; i < 7; i++) await say(`g${i}`, "joinLobby", { playerName: `G${i}` });
  for (const n of ["g3", "g4", "g5"]) await say(n, "leaveLobby");
  await say("g1", "toggleReady");
  await say("g1", "startGame");
  await say("g0", "playerUpdate", { x: 1 });
  await say("g0", "startGame", { levelId: 3 });
  await say("g6", "joinLobby");
  await sleep(3_100);
  await say("g0", "playerUpdate", { x: 1, lane: 2, score: "9" });
  await say("g1", "scoreUpdate", { score: 50 });
  await say("g0", "abilityUsed");
  await say("g0", "playerFinished", { finalScore: 10 });
  await say("g0", "playerFinished", { finalScore: 99 });
  c.g2.socket.close();
  await sleep(200);
  await say("g1", "playerFinished");
  await say("g0", "leaveLobby");
  return tidy(c);
});
