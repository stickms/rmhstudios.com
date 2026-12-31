/**
 * The Rust live hub against the Node hub: one scenario, played by real `socket.io-client` sockets, once on the Node
 * hub alone and once with `LIVE_HUB_RS=1`, where it runs `rmh-live` and hands it the sockets that ask. Each client's events and the rows
 * left behind must be the same.
 *
 *   cargo build -p live-hub && pnpm exec tsx web-rs/crates/live-hub/e2e.ts
 *
 * Needs `DATABASE_URL`, a migrated database that may be emptied of its rows. Takes about three minutes: two rings are
 * let run out.
 */
import { spawn, type ChildProcess } from "node:child_process";
import { createServer } from "node:http";
import { Pool } from "pg";
import { io, type Socket } from "socket.io-client";
import { PROTOCOL_VERSION } from "../../../lib/shared/realtime/protocol";

const ROOT = new URL("../../..", import.meta.url).pathname;
const BIN = process.env.LIVE_HUB_BIN ?? `${ROOT}web-rs/target/debug/rmh-live`;
const DATABASE_URL = process.env.DATABASE_URL!;
const SECRET = "e2e-internal-secret";
const ORIGIN = "http://e2e.test";
const PORT = { node: 7301, rust: 7306, web: 7305 };
const db = new Pool({ connectionString: DATABASE_URL, max: 2 });

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const PEOPLE = [
  "alice",
  "bob",
  "carol",
  "dave",
  "erin",
  "frank",
  "gina",
  "heidi",
  "ivan",
  "judy",
  "mallory",
  "nina",
];

// ─── Rows ───

async function seed(): Promise<void> {
  await db.query(
    `truncate "call", "group_call", "group_call_participant", "group_call_message", "session", "follow", "user_block",
     "notification_preference", "call_mute", "community", "community_member", "chat", "chat_member",
     "feature_restriction", "user" cascade`,
  );
  for (const name of PEOPLE) {
    await db.query(
      `insert into "user" (id, name, email, handle, "createdAt", "updatedAt", "isAdmin", "bannedUntil")
       values ($1, $2, $3, $6, now() - interval '9 days', now(), $4, $5)`,
      [
        name,
        name.toUpperCase(),
        `${name}@e2e.test`,
        name === "gina",
        name === "mallory" ? "2999-01-01" : null,
        name,
      ],
    );
    await session(name, `t-${name}`, "1 day");
  }
  await session("alice", "t-expired", "-1 day");
  const follow = (a: string, b: string) =>
    db.query(
      `insert into "follow" (id, "followerId", "followingId") values ($1, $2, $3)`,
      [`${a}-${b}`, a, b],
    );
  const mutual = async (a: string, b: string) => {
    await follow(a, b);
    await follow(b, a);
  };
  for (const other of ["bob", "dave", "frank", "heidi", "ivan", "judy"])
    await mutual("alice", other);
  await mutual("carol", "bob");
  await mutual("bob", "judy");
  await follow("carol", "alice");
  await block("alice", "dave");
  const prefs = (user: string, privacy: string, answer: string) =>
    db.query(
      `insert into "notification_preference" ("userId", "callPrivacy", "callAnswerMode") values ($1, $2, $3)`,
      [user, privacy, answer],
    );
  await prefs("erin", "nobody", "ring");
  await prefs("frank", "mutuals", "reply_only");
  await prefs("carol", "everyone", "ring");
  await db.query(
    `insert into "call_mute" (id, "userId", "mutedUserId", until) values ('m1', 'heidi', 'alice', now() + interval '1 day')`,
  );
  await db.query(`insert into "chat" (id, kind) values ('dm-ab', 'dm')`);
  for (const u of ["alice", "bob"]) {
    await db.query(
      `insert into "chat_member" (id, "chatId", "userId") values ($1, 'dm-ab', $2)`,
      [u, u],
    );
  }
  for (const [id, priv] of [
    ["open", false],
    ["secret", true],
  ] as const) {
    await db.query(
      `insert into "community" (id, slug, name, "createdById", "isPrivate") values ($1, $2, $3, 'alice', $4)`,
      [id, id, id, priv],
    );
    for (const u of ["alice", "bob", "judy", "dave"]) await member(id, u);
  }
  await db.query(
    `insert into "feature_restriction" (id, "userId", feature, reason) values ('r1', 'ivan', 'message', 'x')`,
  );
  const space = (
    id: string,
    host: string,
    origin: string,
    community: string | null,
    record: boolean,
  ) =>
    db.query(
      `insert into "group_call" (id, "hostId", origin, "communityId", status, title, "recordChat", "startedAt")
       values ($1, $2, $3, $4, 'ACTIVE', $6, $5, now())`,
      [id, host, origin, community, record, id],
    );
  await space("space-profile", "alice", "PROFILE", null, true);
  await space("space-secret", "alice", "COMMUNITY", "secret", false);
}

function session(user: string, token: string, ends: string) {
  return db.query(
    `insert into "session" (id, "userId", token, "expiresAt", "updatedAt") values ($1, $2, $4, now() + $3::interval, now())`,
    [token, user, ends, token],
  );
}
const block = (a: string, b: string) =>
  db.query(
    `insert into "user_block" (id, "blockerId", "blockedId") values ($1, $2, $3)`,
    [`${a}x${b}`, a, b],
  );
const member = (community: string, user: string) =>
  db.query(
    `insert into "community_member" (id, "communityId", "userId") values ($1, $2, $3)`,
    [`${community}-${user}`, community, user],
  );

async function rows(): Promise<unknown> {
  const all = async (sql: string) => (await db.query(sql)).rows;
  return {
    call: await all(
      `select "callerId", "calleeId", "conversationId", status, "connectedAt" is not null as connected,
       "endedAt" is not null as ended, "durationSec" from "call" order by "createdAt", id`,
    ),
    rooms: await all(
      `select "hostId", origin, "communityId", "partyId" is not null as party, "conversationId", status,
       "startedAt" is not null as started, "endedAt" is not null as ended, "peakParticipants", title, pinned
       from "group_call" order by "createdAt", title, "hostId"`,
    ),
    seats: await all(
      `select g."hostId", g.origin, p."userId", p.status, p."joinedAt" is not null as joined,
       p."leftAt" is not null as left, p."durationSec" > 0 as stayed
       from "group_call_participant" p join "group_call" g on g.id = p."callId" order by g."createdAt", g.title, p.id`,
    ),
    messages: await all(
      `select "callId", "userId", body from "group_call_message" order by "createdAt", id`,
    ),
  };
}

// ─── Processes ───

async function ready(port: number): Promise<void> {
  for (let i = 0; i < 200; i++) {
    try {
      if ((await fetch(`http://127.0.0.1:${port}/health`)).ok) return;
    } catch {
      // not yet
    }
    await sleep(100);
  }
  throw new Error(`nothing on ${port}`);
}

const logs: string[] = [];
function start(
  command: string,
  args: string[],
  env: Record<string, string>,
): ChildProcess {
  const child = spawn(command, args, {
    cwd: ROOT,
    env: { ...process.env, ...env },
    stdio: ["ignore", "pipe", "pipe"],
  });
  for (const out of [child.stdout!, child.stderr!])
    out.on("data", (d) => logs.push(String(d)));
  return child;
}

async function hubs(rust: boolean): Promise<() => Promise<void>> {
  const shared = {
    DATABASE_URL,
    SOCKET_CORS_ORIGIN: ORIGIN,
    INTERNAL_API_SECRET: SECRET,
    INTERNAL_API_URL: `http://127.0.0.1:${PORT.web}`,
    REDIS_URL: "",
  };
  const children = [
    start("node_modules/.bin/tsx", ["server/socket-server/index.ts"], {
      ...shared,
      SOCKET_PORT: String(PORT.node),
      // As production switches it on: the Node hub starts the binary itself.
      LIVE_HUB_RS: rust ? "1" : "0",
      LIVE_HUB_URL: "",
      LIVE_HUB_BIN: BIN,
      LIVE_HUB_PORT: String(PORT.rust),
    }),
  ];
  if (rust) await ready(PORT.rust);
  await ready(PORT.node);
  return async () => {
    for (const child of children) {
      const gone = new Promise((r) => child.once("exit", r));
      child.kill("SIGTERM");
      await Promise.race([
        gone,
        sleep(12_000).then(() => child.kill("SIGKILL")),
      ]);
    }
  };
}

// ─── Clients ───

interface Client {
  name: string;
  socket: Socket;
  heard: [string, unknown][];
  live: boolean;
}

let clients: Client[] = [];
/** Ids that the hubs make, by the order they are first seen. */
const names = new Map<string, string>();
let transcript: string[] = [];

function plain(value: unknown, key = ""): unknown {
  if (Array.isArray(value)) return value.map((v) => plain(v));
  if (value && typeof value === "object") {
    const entries = Object.entries(value).sort(([a], [b]) =>
      a.localeCompare(b),
    );
    return Object.fromEntries(entries.map(([k, v]) => [k, plain(v, k)]));
  }
  if (typeof value === "number" && value > 1e12) return "TIME";
  if (
    typeof value === "string" &&
    /^(c[a-z0-9]{20,}|[0-9a-f]{8}-[0-9a-f-]{27}|sm_\w+|pty_[\w-]+)$/.test(value)
  ) {
    if (!names.has(value)) names.set(value, `ID${names.size + 1}`);
    return names.get(value);
  }
  if (key === "durationSec" || key === "retryInMs")
    return typeof value === "number" ? "SOME" : value;
  return value;
}

async function connect(
  who: string,
  live = true,
  auth?: Record<string, unknown>,
): Promise<Client> {
  const socket = io(`http://127.0.0.1:${PORT.node}`, {
    path: "/socket/",
    ...(live ? { query: { hub: "live" } } : {}),
    auth: auth ?? { token: `t-${who}`, protocol: PROTOCOL_VERSION },
    extraHeaders: { origin: ORIGIN },
    reconnection: false,
    transports: ["polling", "websocket"],
  });
  const client: Client = { name: who, socket, heard: [], live };
  socket.onAny((event, data) => client.heard.push([event, data]));
  await new Promise<void>((resolve) => {
    socket.once("connect", () => resolve());
    socket.once("connect_error", (err) => {
      client.heard.push(["connect_error", err.message]);
      resolve();
    });
  });
  // Polling first, then the WebSocket: both go the same way.
  await sleep(60);
  clients.push(client);
  return client;
}

/** Writes down what each client has heard since the last step. */
async function step(label: string, wait = 250): Promise<void> {
  await sleep(wait);
  transcript.push(`## ${label}`);
  for (const [index, client] of clients.entries()) {
    for (const [event, data] of client.heard.splice(0)) {
      // One hub sends a member's news to every socket of theirs that it has: party news to the call sockets and call
      // news to the party's socket, which hear nothing of it. With two hubs each has only its own.
      if (client.live ? event.startsWith("party:") : /^g?call:/.test(event))
        continue;
      transcript.push(
        `${client.name}#${index} ${event} ${JSON.stringify(plain(data))}`,
      );
    }
  }
}

const send = (client: Client, event: string, data?: unknown) =>
  data === undefined
    ? client.socket.emit(event)
    : client.socket.emit(event, data);
function last<T = Record<string, never>>(client: Client, event: string): T {
  const found = [...client.heard].reverse().find((h) => h[0] === event);
  return (found?.[1] ?? {}) as T;
}
/** Sends, waits, and gives the id the sender or another was told. */
async function told(client: Client, event: string): Promise<string> {
  for (let i = 0; i < 60; i++) {
    const id = last<{ callId?: string }>(client, event).callId;
    if (id) return id;
    await sleep(50);
  }
  return "none";
}
const drop = (...gone: Client[]) => gone.forEach((c) => c.socket.disconnect());
const sdp = (type: string) => ({ type, sdp: "v=0" });

// ─── The scenario ───

async function scenario(): Promise<void> {
  const anon = await connect("anon", true, { protocol: PROTOCOL_VERSION });
  await connect("old", true, { token: "t-alice", protocol: "not-ours" });
  const expired = await connect("expired", true, {
    token: "t-expired",
    protocol: PROTOCOL_VERSION,
  });
  const banned = await connect("mallory", true);
  for (const c of [anon, expired, banned]) {
    send(c, "call:invite", { calleeId: "bob" });
    send(c, "gcall:start", { origin: "adhoc", inviteeIds: ["bob"] });
    send(c, "gcall:join", { callId: "x" });
    send(c, "gcall:lookup", { origin: "community", originId: "open" });
    send(c, "gcall:signal", { callId: "x" });
    send(c, "space:chat", { spaceId: "space-profile", body: "hi" });
    send(c, "space:react", { spaceId: "space-profile", emoji: "x" });
  }
  await step("guests");
  drop(anon, expired, banned);
  clients = [];

  const [alice, bob, carol] = [
    await connect("alice"),
    await connect("bob"),
    await connect("carol"),
  ];
  const bob2 = await connect("bob");

  // ─── Who may ring whom ───
  for (const calleeId of [
    "carol",
    "dave",
    "erin",
    "frank",
    "heidi",
    "nina",
    "ivan",
    "alice",
    "",
    "nobody-there",
  ]) {
    send(alice, "call:invite", { calleeId });
    for (
      let i = 0;
      i < 20 &&
      !alice.heard.some(
        (h) => h[0] === "call:ringing" || h[0] === "call:rejected",
      );
      i++
    )
      await sleep(50);
    await sleep(100);
    const ringing = last<{ callId?: string }>(alice, "call:ringing").callId;
    if (ringing) send(alice, "call:cancel", { callId: ringing });
    await step(`invite ${calleeId}`);
  }
  send(alice, "call:invite");
  send(alice, "call:invite", "text");
  send(alice, "call:invite", { calleeId: 7 });
  await step("bad invites");

  // ─── A call ───
  send(alice, "call:invite", { calleeId: "bob", conversationId: "dm-ab" });
  const callId = await told(alice, "call:ringing");
  await step("ringing");
  send(carol, "call:accept", { callId });
  send(carol, "call:hangup", { callId });
  send(alice, "call:accept", { callId });
  send(carol, "call:invite", { calleeId: "bob" });
  send(alice, "call:invite", { calleeId: "judy" });
  await step("others may not touch it; bob is busy");
  send(bob, "call:accept", { callId });
  send(bob, "call:accept", { callId });
  send(bob, "call:decline", { callId: "other" });
  await step("accepted");
  send(alice, "call:signal", { callId, description: sdp("offer"), extra: 1 });
  send(bob, "call:signal", { callId, description: sdp("answer") });
  send(alice, "call:ice", {
    callId,
    candidate: { candidate: "c", sdpMLineIndex: 0, n: 1.5 },
  });
  await step("signalling");
  send(alice, "call:ice", {
    callId,
    candidate: { candidate: "x".repeat(5000) },
  });
  send(alice, "call:signal", { callId, description: "text" });
  send(carol, "call:signal", { callId, description: sdp("offer") });
  send(alice, "call:mute", { callId, muted: 1 });
  send(bob, "call:mute", { callId });
  await step("refused signalling and mute");
  await sleep(1100);
  send(alice, "call:hangup", { callId });
  await step("hangup", 500);

  // ─── Decline, cancel, admin, a dropped caller ───
  send(alice, "call:invite", { calleeId: "bob" });
  send(bob, "call:decline", { callId: await told(alice, "call:ringing") });
  await step("declined", 500);
  const gina = await connect("gina");
  const erin = await connect("erin");
  send(gina, "call:invite", { calleeId: "erin" });
  const admin = await told(gina, "call:ringing");
  send(erin, "call:cancel", { callId: admin });
  await step("an admin rings anybody; the callee may cancel", 500);
  const alice2 = await connect("alice");
  send(alice, "call:invite", { calleeId: "bob" });
  await told(alice, "call:ringing");
  drop(alice);
  await step("one tab closed: still ringing");
  drop(alice2);
  await step("last tab closed", 700);
  clients = clients.filter((c) => c.socket.connected);

  // ─── The limit ───
  const eager = await connect("judy");
  for (let i = 0; i < 22; i++) send(eager, "call:invite", { calleeId: "erin" });
  await step("twenty a minute", 1500);
  drop(eager);
  clients = clients.filter((c) => c.socket.connected);

  // ─── An ad-hoc group call ───
  const a = await connect("alice");
  const judy = await connect("judy");
  const dave = await connect("dave");
  send(a, "gcall:start", { origin: "adhoc" });
  send(a, "gcall:start", { origin: "elsewhere" });
  send(a, "gcall:start", { origin: "adhoc", inviteeIds: ["dave"] });
  await step("nobody to ring");
  send(a, "gcall:start", {
    origin: "adhoc",
    inviteeIds: ["bob", "carol", "dave", "bob", "x".repeat(65)],
    conversationId: "dm-ab",
  });
  const room = await told(a, "gcall:joined");
  await step("started", 500);
  send(a, "call:invite", { calleeId: "bob" });
  send(judy, "gcall:join", { callId: room });
  await sleep(200);
  send(judy, "gcall:leave", { callId: room });
  send(judy, "gcall:end", { callId: room });
  send(judy, "gcall:invite", { callId: room, userIds: ["bob"] });
  send(judy, "gcall:decline", { callId: room });
  send(judy, "gcall:state", { callId: room, muted: true });
  send(judy, "gcall:signal", {
    callId: room,
    to: "alice",
    description: sdp("answer"),
  });
  send(judy, "gcall:ice", { callId: "no-such", to: "alice" });
  await step("a stranger");
  send(bob, "gcall:join", { callId: room });
  await step("bob joins", 500);
  send(carol, "gcall:decline", { callId: room });
  await step("carol declines", 500);
  send(a, "gcall:signal", {
    callId: room,
    to: "bob",
    description: sdp("answer"),
  });
  send(a, "gcall:signal", {
    callId: room,
    to: "bob",
    description: sdp("offer"),
  });
  await sleep(100);
  send(bob, "gcall:signal", {
    callId: room,
    to: "alice",
    description: sdp("answer"),
  });
  await sleep(100);
  send(bob, "gcall:signal", {
    callId: room,
    to: "bob",
    description: sdp("answer"),
  });
  send(bob2, "gcall:signal", {
    callId: room,
    to: "alice",
    description: sdp("answer"),
  });
  send(a, "gcall:ice", {
    callId: room,
    to: "bob",
    candidate: { candidate: "" },
  });
  send(a, "gcall:ice", { callId: room, to: "bob", candidate: {} });
  send(a, "gcall:ice", { callId: room, to: "bob" });
  send(a, "gcall:ice", {
    callId: room,
    to: "bob",
    candidate: { candidate: "é".repeat(5000) },
  });
  send(a, "gcall:signal", {
    callId: room,
    to: "bob",
    description: { type: "offer" },
  });
  await step("signalling");
  send(a, "gcall:state", { callId: room, muted: true });
  send(a, "gcall:state", { callId: room, muted: "yes" });
  send(bob2, "gcall:state", { callId: room, muted: true });
  await step("mute");
  send(bob, "gcall:end", { callId: room });
  send(bob, "gcall:invite", { callId: room, userIds: ["carol", "judy"] });
  await step("not the host; an invite that reaches judy");
  // A block between two who are not the sender keeps the second out of the room.
  const mutualFriend = await connect("ivan");
  await block("ivan", "bob");
  send(a, "gcall:invite", { callId: room, userIds: ["ivan"] });
  await step("a block between two others", 500);
  await db.query(`delete from "user_block" where id = 'ivanxbob'`);
  send(a, "gcall:invite", { callId: room, userIds: ["frank"] });
  await step("one who is not rung", 500);
  drop(mutualFriend);
  clients.splice(clients.indexOf(mutualFriend), 1);
  // A block that is newer than the ring keeps its two apart.
  await block("judy", "bob");
  send(judy, "gcall:join", { callId: room });
  await step("blocked at the door", 500);
  await db.query(`delete from "user_block" where id = 'judyxbob'`);
  send(bob2, "gcall:join", { callId: room });
  await step("the leg moves to another tab", 500);
  await sleep(1100);
  send(a, "gcall:leave", { callId: room });
  await step("the host leaves and the room ends", 700);

  send(a, "gcall:start", { origin: "adhoc", inviteeIds: ["bob"] });
  const again = await told(a, "gcall:joined");
  await step("rung again");
  send(a, "gcall:end", { callId: again });
  await step("and ended", 500);
  send(a, "gcall:start", { origin: "adhoc", inviteeIds: ["bob"] });
  const soon = await told(a, "gcall:joined");
  await step("rung a third time, too soon", 500);
  send(a, "gcall:end", { callId: soon });
  await step("clear", 500);
  send(a, "gcall:start", {
    origin: "adhoc",
    inviteeIds: ["ivan", "heidi", "erin", "frank"],
  });
  await step("nobody can be rung");

  // ─── A community's room ───
  const nina = await connect("nina");
  send(nina, "gcall:lookup", { origin: "community", originId: "open" });
  await sleep(250);
  send(nina, "gcall:lookup", { origin: "adhoc", originId: "open" });
  send(nina, "gcall:start", { origin: "community", originId: "open" });
  await sleep(250);
  send(nina, "gcall:start", { origin: "community" });
  await sleep(200);
  send(judy, "gcall:lookup", { origin: "community", originId: "open" });
  await step("lookup");
  send(a, "gcall:start", { origin: "community", originId: "open" });
  const hall = await told(a, "gcall:joined");
  await step("opened", 500);
  send(nina, "gcall:join", { callId: hall });
  send(a, "gcall:invite", { callId: hall, userIds: ["bob", "nina", "dave"] });
  await step("a ping reaches members alone", 500);
  send(dave, "gcall:start", { origin: "community", originId: "open" });
  await step("a block keeps dave out", 500);
  send(bob2, "gcall:start", { origin: "community", originId: "open" });
  await step("starting what is open joins it", 500);
  send(bob2, "gcall:join", { callId: hall });
  send(a, "gcall:leave", { callId: hall });
  await step("one stays, and so does the room", 500);
  send(a, "gcall:join", { callId: hall });
  await step("back in", 500);
  // A dropped socket's seat is held for the one that comes back.
  drop(bob2);
  await step("bob drops", 300);
  send(bob, "gcall:join", { callId: hall });
  await step("and is back in the same seat", 500);
  send(bob, "gcall:leave", { callId: hall });
  send(a, "gcall:leave", { callId: hall });
  await step("empty", 700);
  clients = clients.filter((c) => c.socket.connected);

  // ─── A party's room: the party is the Node hub's ───
  const lead = await connect("alice", false);
  const follower = await connect("bob", false);
  send(lead, "party:create");
  await sleep(200);
  const partyId = last<{ id?: string }>(lead, "party:state").id ?? "none";
  send(lead, "party:invite", { userId: "bob" });
  await sleep(400);
  send(follower, "party:accept", { partyId });
  await step("a party", 400);
  send(judy, "gcall:start", { origin: "party", originId: partyId });
  send(a, "gcall:start", { origin: "party", originId: partyId });
  const den = await told(a, "gcall:joined");
  send(bob, "gcall:lookup", { origin: "party", originId: partyId });
  await step("its voice", 600);
  send(bob, "gcall:join", { callId: den });
  await step("bob joins it", 600);
  send(lead, "party:kick", { userId: "bob" });
  await step("put out of the party, out of its voice", 900);
  send(bob, "gcall:join", { callId: den });
  await step("and not back", 600);
  send(a, "gcall:end", { callId: den });
  await step("ended by the host", 600);
  drop(lead, follower, dave);
  clients = clients.filter((c) => c.socket.connected);

  // ─── Live rooms ───
  const ivan = await connect("ivan");
  const watcher = await connect("watcher", true, {
    protocol: PROTOCOL_VERSION,
  });
  send(watcher, "space:join", { spaceId: "space-profile" });
  await sleep(200);
  send(watcher, "space:join", { spaceId: "space-secret" });
  send(nina, "space:join", { spaceId: "space-secret" });
  send(a, "space:join", { spaceId: "nowhere" });
  await sleep(200);
  send(judy, "space:join", { spaceId: "space-secret" });
  await step("joins", 500);
  send(a, "space:join", { spaceId: "space-profile" });
  await step("host", 400);
  send(bob, "space:join", { spaceId: "space-profile" });
  await step("listener", 400);
  send(ivan, "space:join", { spaceId: "space-profile" });
  await step("another", 400);
  send(bob, "space:chat", {
    spaceId: "space-profile",
    body: "  <b>\"hello\" & 'welcome'</b>  ",
  });
  send(bob, "space:chat", { spaceId: "space-profile", body: "   " });
  send(carol, "space:chat", { spaceId: "space-profile", body: "not joined" });
  await sleep(200);
  send(ivan, "space:chat", { spaceId: "space-profile", body: "timed out" });
  await step("chat", 600);
  send(bob, "space:react", { spaceId: "space-profile", emoji: "123456789abc" });
  send(watcher, "space:react", { spaceId: "space-profile", emoji: "x" });
  send(bob, "space:pin", {
    spaceId: "space-profile",
    pinned: { kind: "url", ref: "x" },
  });
  await sleep(100);
  send(a, "space:pin", {
    spaceId: "space-profile",
    pinned: { kind: "script", ref: "x" },
  });
  send(a, "space:pin", {
    spaceId: "space-profile",
    pinned: { kind: "url", ref: "x".repeat(501) },
  });
  send(a, "space:pin", {
    spaceId: "space-profile",
    pinned: { kind: "url", ref: "https://e2e.test", junk: 1 },
  });
  await step("react and pin", 500);
  send(bob, "safety:slowmode:space:set", {
    spaceId: "space-profile",
    seconds: 30,
  });
  send(a, "safety:slowmode:space:set", {
    spaceId: "space-profile",
    seconds: 31,
  });
  send(a, "safety:slowmode:space:set", {
    spaceId: "space-profile",
    seconds: "30",
  });
  send(a, "safety:slowmode:space:set", {
    spaceId: "space-profile",
    seconds: 30,
  });
  await step("slow mode", 400);
  send(bob, "space:chat", { spaceId: "space-profile", body: "one" });
  await step("first", 400);
  send(bob, "space:chat", { spaceId: "space-profile", body: "two" });
  send(a, "space:chat", {
    spaceId: "space-profile",
    body: "the host waits for nobody",
  });
  await step("too soon", 500);
  send(bob, "gcall:lookup", { origin: "profile", originId: "space-profile" });
  await sleep(200);
  send(a, "gcall:start", { origin: "profile", originId: "space-profile" });
  await step("the room gets a voice", 600);
  send(bob, "gcall:join", { callId: "space-profile" });
  await sleep(200);
  send(carol, "gcall:lookup", { origin: "profile", originId: "space-profile" });
  await step("listeners speak", 600);
  send(bob, "space:end", { spaceId: "space-profile" });
  await step("only the host ends it", 300);
  send(bob, "space:leave", { spaceId: "space-profile" });
  await step("leaving", 300);
  send(a, "space:end", { spaceId: "space-profile" });
  await step("ended, voice and all", 800);
  send(a, "space:join", { spaceId: "space-profile" });
  await step("gone", 400);
  drop(...clients);
  clients = [];
  await sleep(500);

  // ─── A room that is scheduled, and goes live over HTTP ───
  await db.query(
    `insert into "group_call" (id, "hostId", origin, status, title, "recordChat", "scheduledAt")
     values ('space-later', 'alice', 'PROFILE', 'SCHEDULED', 'later', false, now())`,
  );
  const early = await connect("bob");
  send(early, "space:join", { spaceId: "space-later" });
  await step("before it starts", 400);
  send(early, "space:chat", { spaceId: "space-later", body: "too early" });
  await step("no lines yet", 400);
  await db.query(
    `update "group_call" set status = 'ACTIVE', "startedAt" = now() where id = 'space-later'`,
  );
  const host = await connect("alice");
  send(host, "space:join", { spaceId: "space-later" });
  await sleep(300);
  send(early, "space:chat", { spaceId: "space-later", body: "now" });
  await step("live, and the early one is heard", 600);
  drop(early, host);
  clients = [];
  await sleep(300);

  // ─── A session that ends while its socket is open ───
  await db.query(
    `insert into "session" (id, "userId", token, "expiresAt", "updatedAt") values ('gone', 'nina', 't-gone', now() + interval '1 day', now())`,
  );
  const leaver = await connect("leaver", true, {
    token: "t-gone",
    protocol: PROTOCOL_VERSION,
  });
  for (
    let i = 0;
    i < 60 && leaver.socket.io.engine.transport.name !== "websocket";
    i++
  )
    await sleep(50);
  transcript.push(`transport ${leaver.socket.io.engine.transport.name}`);
  leaver.socket.on("disconnect", (reason) =>
    leaver.heard.push(["disconnect", reason]),
  );
  await db.query(`delete from "session" where id = 'gone'`);
  await sleep(61_000);
  send(leaver, "space:leave", {});
  await step("revoked", 1500);
  drop(leaver);
  clients = [];

  // ─── A ring that runs out ───
  const x = await connect("alice");
  const y = await connect("bob");
  send(x, "call:invite", { calleeId: "bob" });
  await step("ringing", 500);
  await step("missed", 46_000);
  send(x, "gcall:start", { origin: "adhoc", inviteeIds: ["bob"] });
  await step("ringing a room", 700);
  await step("unanswered", 46_000);
  drop(x, y);
  clients = [];
}

// ─── Both ways ───

async function run(rust: boolean) {
  await seed();
  names.clear();
  transcript = [];
  clients = [];
  logs.length = 0;
  const replies: unknown[] = [];
  const web = createServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      replies.push({
        path: req.url,
        secret: req.headers["x-internal-secret"] === SECRET,
        body: JSON.parse(body),
      });
      res.end("{}");
    });
  });
  await new Promise<void>((r) => web.listen(PORT.web, r));
  const stop = await hubs(rust);
  try {
    await scenario();
    await sleep(700);
    return {
      transcript: transcript.join("\n"),
      rows: JSON.stringify(await rows(), null, 1),
      replies: replies
        .map((r) => JSON.stringify(plain(r)))
        .sort()
        .join("\n"),
    };
  } finally {
    await stop();
    web.close();
    const { writeFileSync } = await import("node:fs");
    writeFileSync(
      `${ROOT}web-rs/target/live-hub-${rust ? "rust" : "node"}.log`,
      logs.join(""),
    );
  }
}

async function main() {
  const { writeFileSync } = await import("node:fs");
  const node = await run(false);
  const rust = await run(true);
  let same = true;
  for (const part of ["transcript", "rows", "replies"] as const) {
    writeFileSync(`${ROOT}web-rs/target/live-hub-node.${part}`, node[part]);
    writeFileSync(`${ROOT}web-rs/target/live-hub-rust.${part}`, rust[part]);
    const equal = node[part] === rust[part];
    same &&= equal;
    console.log(
      `${part}: ${equal ? "the same" : "DIFFERENT"} (${node[part].split("\n").length} lines)`,
    );
  }
  await db.end();
  process.exit(same ? 0 : 1);
}

void main();
