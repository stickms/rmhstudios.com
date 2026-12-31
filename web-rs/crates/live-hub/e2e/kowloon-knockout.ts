// Kowloon Knockout's script against both hubs, with a party (which stays with Node) queuing it.
import { io, type Socket } from "socket.io-client";
import { PROTOCOL_VERSION } from "../../../../lib/shared/realtime/protocol";
import { compare, db, seedPeople, sleep, type Client } from "./harness";

async function seed() {
  await seedPeople();
  await db.query(
    `insert into "follow" (id, "followerId", "followingId") values ('f1', 'bob', 'alice')`,
  );
}

/** A socket for the party, which asks for no hub. */
async function partier(name: string) {
  const socket: Socket = io(`http://127.0.0.1:${process.env.E2E_PORT}`, {
    path: "/socket/",
    transports: ["websocket"],
    extraHeaders: { origin: "http://e2e.test" },
    auth: { protocol: PROTOCOL_VERSION, token: `t-${name}` },
  });
  const heard: [string, any][] = [];
  socket.onAny((event, data) => heard.push([event, data]));
  await new Promise<void>((resolve) => socket.once("connect", () => resolve()));
  return { socket, heard };
}

void compare(
  "kowloon-knockout",
  seed,
  async (connect) => {
    const a = await connect("alice");
    const b = await connect(null);
    const c = await connect(null);
    const kk = (client: Client, event: string, data?: unknown) => client.emit(`kk:${event}`, data);
    const code = (client: Client) => (client.heard.find(([e]) => e === "kk:room_created")![1] as { code: string }).code;
    await kk(b, "join_room", { code: "nope" });
    await kk(a, "create_room", { mode: "teams", fighterModel: "tf2_spy" });
    const room = code(a);
    await kk(b, "list_lobbies");
    await kk(b, "join_room", { code: room.toLowerCase(), fighterClass: "night_crane", fighterModel: "nobody" });
    await kk(b, "set_fighter", { fighterClass: 5, fighterModel: "portal_chell" });
    await kk(b, "set_config", { mode: "ffa" });
    await kk(a, "set_config", { arenaSize: 2.5, maxRounds: 9, isPublic: false, mode: "teams" });
    await kk(a, "set_config", { arenaSize: 9, maxRounds: 0, mode: "teams" });
    await kk(c, "list_lobbies");
    await kk(b, "start");
    await kk(a, "start");
    await kk(c, "join_room", { code: room });
    await kk(b, "input", { input: { x: 1 } });
    await kk(a, "input", { input: { x: 2 } });
    await kk(a, "snapshot", { t: 3 });
    const token = (b.heard.find(([e]) => e === "kk:match_start")![1] as { resumeToken: string }).resumeToken;
    b.socket.close();
    await sleep(200);
    await kk(c, "resume", { code: room, token: "wrong" });
    await kk(c, "resume", { code: room, token });
    await kk(a, "return_lobby");
    await kk(c, "leave");
    await kk(a, "leave");
    await kk(c, "resume", { code: room, token });

    // The party's room is made where the game is.
    const lead = await partier("alice");
    const mate = await partier("bob");
    lead.socket.emit("party:create");
    await sleep(150);
    lead.socket.emit("party:invite", { userId: "bob" });
    await sleep(300);
    mate.socket.emit("party:accept", { partyId: mate.heard.find(([e]) => e === "party:invited")![1].partyId });
    await sleep(150);
    lead.socket.emit("party:queue", { game: "kowloon-knockout" });
    await sleep(400);
    const ticket = mate.heard.find(([e]) => e === "party:ticket")![1];
    const d = await connect("alice");
    await kk(d, "join_room", { code: ticket.roomId });
    lead.socket.close();
    mate.socket.close();
    // The game's events (the party's come over a socket of their own), without the offsets the Node hub adds for its
    // connection recovery.
    return [a.heard, b.heard, c.heard, d.heard].map((heard) =>
      heard.filter(([event]) => event.startsWith("kk:")).map((told) => told.slice(0, 2)),
    );
  },
  (value) => {
    const codes: string[] = [];
    return JSON.parse(JSON.stringify(value), (key, v) => {
      if (key === "resumeToken") return /^[0-9a-f]{32}$/.test(v) ? "token" : v;
      if (key !== "code" || !/^[A-HJ-NP-Z2-9]{6}$/.test(v)) return v;
      if (!codes.includes(v)) codes.push(v);
      return `code${codes.indexOf(v)}`;
    });
  },
);
