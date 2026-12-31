import { compare, seedPeople, sleep, type Client } from "./harness";
import { tidy } from "./tidy";

await compare("velum", seedPeople, async (connect) => {
  const c: Record<string, Client> = { alice: await connect("alice") };
  for (let i = 0; i < 8; i++) c[`g${i}`] = await connect(null);
  await c.alice.emit("velum:createLobby", {});
  const { roomId } = c.alice.heard[0][1] as { roomId: string };
  await c.g0.emit("velum:joinLobby", { roomId: "nope" });
  for (let i = 0; i < 8; i++) await c[`g${i}`].emit("velum:joinLobby", { roomId, playerName: i ? ` <G${i}> ` : null });
  await c.g0.emit("velum:toggleReady", { roomId });
  await c.g0.emit("velum:startGame", { roomId });
  await c.alice.emit("velum:startGame", { roomId });
  await c.g0.emit("velum:playerState", { roomId, x: 1.5, y: 2, speed: "no", drifting: 1 });
  await c.g0.emit("velum:chat", { roomId, text: "  <hi> \"there\" " });
  await c.g0.emit("velum:chat", { roomId, text: "<>" });
  await c.alice.emit("velum:leaveLobby", { roomId });
  c.g0.socket.close();
  await sleep(200);
  return tidy(c);
});
