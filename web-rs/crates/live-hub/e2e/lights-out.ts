import { compare, seedPeople, sleep, type Client } from "./harness";
import { tidy } from "./tidy";

await compare("lights-out", seedPeople, async (connect) => {
  const c: Record<string, Client> = {};
  for (const n of ["a", "b", "again"]) c[n] = await connect(null);
  const say = (who: string, event: string, data = {}, discordId = who) =>
    c[who].emit(`lights-out:${event}`, { instanceId: "i1", discordId, ...data });
  await say("a", "join", { username: "A" });
  await say("b", "join", { avatar: "pic" });
  await say("b", "start");
  await say("b", "set-mode", { raceMode: "moves" });
  await say("a", "set-mode", { raceMode: "x" });
  await say("a", "set-mode", { raceMode: "moves" });
  await say("a", "start");
  await say("a", "ready", { ready: 1 });
  await say("b", "ready", { ready: true });
  await say("a", "start");
  await say("a", "update", { moves: 2 });
  await sleep(3_100);
  await say("a", "update", { status: "solved", moves: 5, finishedAt: 77 });
  await say("a", "return");
  await say("b", "update", { status: "dnf" });
  await say("b", "return");
  await say("a", "return");
  await say("again", "join", { username: null }, "b");
  c.a.socket.close();
  await sleep(200);
  await say("again", "leave", {}, "b");
  for (let i = 0; i < 6; i++) await say("again", "join", {}, "z");
  return tidy(c);
});
