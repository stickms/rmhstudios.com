/**
 * RMHTube in Node and in Rust, driven by the same events from the real `socket.io-client` against the same database,
 * one after the other: what each client hears and what each writes has to be the same.
 *
 *   cargo build -p site-tube   (in web-rs)
 *   pnpm exec tsx testing/integration/rust-tube/compare.ts [only-this-scenario]
 *
 * Needs `DATABASE_URL` and `REDIS_URL`. The database has to be one of its own: every watch room in it is deleted.
 */
import { spawn, type ChildProcess } from "node:child_process";
import { isDeepStrictEqual } from "node:util";
import { io, type Socket } from "socket.io-client";
import { Client } from "pg";
import Redis from "ioredis";
import { PROTOCOL_VERSION } from "../../../lib/shared/realtime/protocol";

const root = new URL("../../..", import.meta.url).pathname;
const DATABASE_URL = process.env.DATABASE_URL!;
const REDIS_URL = process.env.REDIS_URL!;
const PORT = Number(process.env.TUBE_COMPARE_PORT ?? 7493);
const URL_ = `http://127.0.0.1:${PORT}`;
const only = process.argv[2];

const db = new Client({ connectionString: DATABASE_URL });
const redis = new Redis(REDIS_URL);
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

// ─── People ─────────────────────────────────────────────────────

const PEOPLE = [
  "host",
  "ann",
  "bob",
  "cat",
  "gag",
  "ban",
  "old",
  "gone",
] as const;
type Who = (typeof PEOPLE)[number];
const id = (who: Who) => `tc-${who}`;
const token = (who: Who) => `tc-token-${who}`;

async function seed(): Promise<void> {
  const ids = PEOPLE.map(id);
  const q = (sql: string, params: unknown[] = []) => db.query(sql, params);
  for (const table of [
    "rmhtube_subtitle",
    "rmhtube_chat_message",
    "rmhtube_queue_item",
    "rmhtube_room_member",
  ])
    await q(`DELETE FROM "${table}"`);
  await q('DELETE FROM "rmhtube_room"');
  await q('DELETE FROM "rmhtube_heat_bucket"');
  await q('DELETE FROM "rmhtube_watch_day" WHERE "userId" = ANY($1)', [ids]);
  await q('DELETE FROM "rmhtube_user_stats" WHERE "userId" = ANY($1)', [ids]);
  await q('DELETE FROM "playlist" WHERE "userId" = ANY($1)', [ids]);
  await q('DELETE FROM "user_block" WHERE "blockerId" = ANY($1)', [ids]);
  await q('DELETE FROM "feature_restriction" WHERE "userId" = ANY($1)', [ids]);
  await q('DELETE FROM "session" WHERE "userId" = ANY($1)', [ids]);
  await q('DELETE FROM "user" WHERE "id" = ANY($1)', [ids]);
  for (const who of PEOPLE) {
    await q(
      `INSERT INTO "user" ("id","name","email","image","createdAt","updatedAt","bannedUntil")
       VALUES ($1,$2,$3,$4, now() - interval '30 days', now(), $5)`,
      [
        id(who),
        who === "cat" ? "" : `Name ${who}`,
        `${who}@tube.test`,
        who === "ann" ? "https://img.test/ann.png" : null,
        who === "ban" ? new Date(Date.now() + 86_400_000) : null,
      ],
    );
    await q(
      `INSERT INTO "session" ("id","userId","token","expiresAt","updatedAt") VALUES ($1,$2,$3,$4,now())`,
      [
        `tc-s-${who}`,
        id(who),
        token(who),
        new Date(Date.now() + (who === "old" ? -1000 : 86_400_000)),
      ],
    );
  }
  await q(
    `INSERT INTO "feature_restriction" ("id","userId","feature","reason") VALUES ('tc-r1',$1,'message','test')`,
    [id("gag")],
  );
  await q(
    `INSERT INTO "feature_restriction" ("id","userId","feature","reason","liftedAt") VALUES ('tc-r2',$1,'message','test', now())`,
    [id("bob")],
  );
  await q(
    `INSERT INTO "rmhtube_user_stats" ("userId","updatedAt","paused") VALUES ($1, now(), true)`,
    [id("cat")],
  );
  const list = async (
    pl: string,
    owner: Who,
    name: string,
    urls: (string | null)[],
  ) => {
    await q(
      `INSERT INTO "playlist" ("id","userId","name","itemCount","updatedAt") VALUES ($1,$2,$3,$4,now())`,
      [pl, id(owner), name, urls.length],
    );
    for (const [i, url] of urls.entries()) {
      await q(
        `INSERT INTO "playlist_item" ("id","playlistId","position","externalId","title","url","durationMs","thumbnail") VALUES ($1,$2,$3,$4,$5,$6,$7,$8)`,
        [
          `${pl}i${i}`,
          pl,
          i,
          `x${i}`,
          i === 2 ? "" : `Track ${i}`,
          url,
          i % 2 ? 61_500 : null,
          i === 1 ? "https://img.test/1.jpg" : null,
        ],
      );
    }
  };
  await list("cplaylisthost1", "host", "Mine", [
    "https://youtu.be/dQw4w9WgXcQ?t=5",
    "https://example.com/page",
    "https://v.test/a.mp4",
    null,
    "https://vimeo.com/123456",
  ]);
  await list("cplaylistann12", "ann", "Hers", ["https://v.test/b.mp4"]);
  await list("cplaylistblock", "bob", "Blocked", ["https://v.test/c.mp4"]);
  await q(
    `INSERT INTO "playlist_collaborator" ("id","playlistId","userId") VALUES ('tc-c1','cplaylistblock',$1), ('tc-c2','cplaylistann12',$1)`,
    [id("host")],
  );
  await q(
    `INSERT INTO "user_block" ("id","blockerId","blockedId") VALUES ('tc-b1',$1,$2)`,
    [id("bob"), id("host")],
  );
  await q(
    `INSERT INTO "rmhtube_room" ("id","name","hostId","updatedAt","moderatedAt","closedAt") VALUES ('GONE22','Bad Name',$1,now(),now(),now())`,
    [id("host")],
  );
}

// ─── Servers ────────────────────────────────────────────────────

type Kind = "node" | "rust";
const ENV = {
  RMHTUBE_PORT: String(PORT),
  RMHTUBE_CORS_ORIGIN: "http://site.test",
  DATABASE_URL,
  REDIS_URL,
  RMHTUBE_GRACE_MS: "1500",
  RMHTUBE_LEADER_FAILOVER_MS: "400",
  RMHTUBE_SYNC_HEARTBEAT_MS: "600000",
  LOG_LEVEL: "warn",
};

let logs = "";
async function start(
  kind: Kind,
  extra: Record<string, string> = {},
): Promise<ChildProcess> {
  const [command, args] =
    kind === "node"
      ? ["node", ["--import", "tsx", "server/rmhtube/index.ts"]]
      : [`${root}web-rs/target/debug/rmh-tube`, []];
  const child = spawn(command as string, args as string[], {
    cwd: root,
    env: { ...process.env, ...ENV, ...extra },
    stdio: ["ignore", "pipe", "pipe"],
  });
  child.stdout!.on("data", (d) => (logs += d));
  child.stderr!.on("data", (d) => (logs += d));
  for (let i = 0; i < 300; i++) {
    try {
      if ((await fetch(`${URL_}/health`)).ok) return child;
    } catch {
      /* not yet */
    }
    await sleep(100);
  }
  throw new Error(`${kind} did not start:\n${logs.slice(-4000)}`);
}

async function stop(child: ChildProcess): Promise<number | null> {
  const done = new Promise<number | null>((resolve) =>
    child.once("exit", (code) => resolve(code)),
  );
  child.kill("SIGTERM");
  return done;
}

// ─── Clients ────────────────────────────────────────────────────

let heard: [string, string, unknown, number][] = [];
let lastHeard = Date.now();
const note = (who: string, event: string, payload: unknown, extra = 0) => {
  heard.push([who, event, payload, extra]);
  lastHeard = Date.now();
};

interface Peer {
  who: Who;
  socket: Socket;
  send: (event: string, payload?: unknown) => Promise<void>;
  rooms: { roomId?: string };
  items: string[];
  messages: string[];
  subtitles: string[];
}

/** Waits until nobody has heard anything for a while. */
async function quiet(ms = 160): Promise<void> {
  lastHeard = Date.now();
  const began = Date.now();
  while (Date.now() - lastHeard < ms && Date.now() - began < 8000)
    await sleep(20);
}

const peers: Peer[] = [];
const shared = {
  room: "",
  items: [] as string[],
  messages: [] as string[],
  subtitles: [] as string[],
};

function connect(
  who: Who,
  auth: Record<string, unknown> = {},
  options: Record<string, unknown> = {},
): Promise<Peer> {
  const socket = io(URL_, {
    path: "/rmhtube-ws/",
    auth: { token: token(who), protocol: PROTOCOL_VERSION, ...auth },
    reconnection: false,
    ...options,
  });
  const peer: Peer = {
    who,
    socket,
    rooms: {},
    items: [],
    messages: [],
    subtitles: [],
    send: async (event, payload) => {
      if (payload === undefined) socket.emit(event);
      else socket.emit(event, payload);
      await quiet();
    },
  };
  socket.onAny((event: string, first: unknown, ...rest: unknown[]) => {
    // A broadcast with nothing to say carries only the offset that recovery adds, where a payload would be.
    const bare =
      event === "rmhtube:room:disbanded" ||
      (event === "rmhtube:room:kicked" && typeof first === "string");
    const payload = bare ? null : first;
    note(who, event, payload, bare ? rest.length + 1 : rest.length);
    const p = payload as
      | {
          roomId: string;
          type: string;
          payload: {
            item: { id: string };
            items: { id: string }[];
            id: string;
            subtitles: { id: string }[];
          };
        }
      | undefined;
    if (event === "rmhtube:room:created") shared.room = p!.roomId;
    if (event === "rmhtube:room:action") {
      if (p!.type === "QUEUE_ITEM_ADDED") shared.items.push(p!.payload.item.id);
      if (p!.type === "QUEUE_PLAYLIST_ADDED")
        for (const item of p!.payload.items) shared.items.push(item.id);
      if (p!.type === "CHAT_MESSAGE") shared.messages.push(p!.payload.id);
      if (p!.type === "QUEUE_ITEM_SUBTITLES")
        for (const s of p!.payload.subtitles) shared.subtitles.push(s.id);
      // Every member hears these: keep one of each.
      shared.items = [...new Set(shared.items)];
      shared.messages = [...new Set(shared.messages)];
      shared.subtitles = [...new Set(shared.subtitles)];
    }
  });
  socket.on("disconnect", (reason) => note(who, "disconnect", reason));
  peers.push(peer);
  return new Promise((resolve) => {
    socket.on("connect", () => {
      note(who, "connect", null);
      setTimeout(() => resolve(peer), 80);
    });
    socket.on("connect_error", (error: Error & { data?: unknown }) => {
      note(who, "connect_error", {
        message: error.message,
        data: error.data ?? null,
      });
      resolve(peer);
    });
  });
}

// ─── Scenarios ──────────────────────────────────────────────────

const C = (name: string) => `rmhtube:${name}`;
const yt = (n: string) =>
  `https://www.youtube.com/watch?v=${n.padEnd(11, "x")}`;

async function party(): Promise<{ host: Peer; ann: Peer; bob: Peer }> {
  const host = await connect("host");
  const ann = await connect("ann");
  const bob = await connect("bob");
  await host.send(C("room:create"), {
    name: ' The <b>"Room"</b> ',
    settings: { isPublic: true },
  });
  await ann.send(C("room:join"), { roomId: shared.room.toLowerCase() });
  await bob.send(C("room:join"), { roomId: shared.room });
  return { host, ann, bob };
}

const scenarios: Record<string, () => Promise<void>> = {
  async auth() {
    await connect("host", { token: undefined });
    await connect("host", { token: "" });
    await connect("host", { token: 5 });
    await connect("host", { token: "nobody" });
    await connect("old");
    await connect("ban");
    await connect("host", { protocol: "ffff" });
    await connect("host", { protocol: undefined });
    const ws = await connect("ann", {}, { transports: ["websocket"] });
    await ws.send(C("sync:ping"), { clientTime: 5 });
    const polling = await connect("bob", {}, { transports: ["polling"] });
    await polling.send(C("sync:ping"), { clientTime: 6 });
    // A second tab sends the first away.
    const one = await connect("cat");
    await one.send(C("room:create"), {});
    await connect("cat");
    await quiet(300);
  },

  async doors() {
    const host = await connect("host");
    const ann = await connect("ann");
    const bob = await connect("bob");
    await ann.send(C("room:join"), { roomId: "NOSUCH" });
    await ann.send(C("room:join"), { roomId: "GONE22" });
    await host.send(C("room:create"), { name: "bad name" });
    await host.send(C("room:create"), {
      name: "Locked",
      settings: { password: "pw1", isPublic: true, maxMembers: 2 },
    });
    await ann.send(C("room:join"), { roomId: shared.room });
    await ann.send(C("room:join"), { roomId: shared.room, password: "pw" });
    await ann.send(C("room:join"), { roomId: shared.room, password: "pw1" });
    await ann.send(C("room:join"), { roomId: shared.room });
    await bob.send(C("room:join"), { roomId: shared.room, password: "pw1" });
    for (let i = 0; i < 5; i++)
      await bob.send(C("room:join"), {
        roomId: shared.room,
        password: `no${i}`,
      });
    await bob.send(C("room:join"), { roomId: shared.room, password: "pw1" });
    await bob.send(C("room:browse"), {});
    await bob.send(C("room:check_history"), {
      roomIds: [shared.room, "NOSUCH"],
    });
    await host.send(C("room:update_settings"), {
      settings: {
        isPublic: false,
        password: null,
        maxMembers: 50,
        customReactions: ["a", "b", "c", "d"],
        waitForSlowPeers: false,
      },
    });
    await bob.send(C("room:browse"), { limit: 5 });
    for (let i = 0; i < 4; i++) await ann.send(C("room:create"), {});
    await ann.send(C("room:leave"), {});
    await ann.send(C("room:leave"));
    await ann.send(C("room:kick"), "nonsense");
    await ann.send("unknown:event", {});
  },

  async powers() {
    const { host, ann, bob } = await party();
    for (const [event, payload] of [
      ["room:kick", { targetUserId: id("bob") }],
      ["room:transfer_host", { targetUserId: id("ann") }],
      ["room:update_settings", { settings: { isPublic: false } }],
      ["room:set_leader", { targetUserId: id("ann") }],
      ["room:ban", { targetUserId: id("bob") }],
      ["room:unban", { targetUserId: id("bob") }],
      ["room:create_invite", {}],
      ["chat:pin", { messageId: null }],
      ["party:predict_open", { question: "Will it?" }],
      [
        "party:bingo_start",
        { pool: Array.from({ length: 24 }, (_, i) => `s${i}`) },
      ],
      ["party:bingo_call", { square: "s1" }],
      ["party:bingo_end", {}],
      ["party:predict_resolve", { outcome: "yes" }],
      ["queue:reorder", { itemId: "x", newPosition: 0 }],
      ["queue:play_item", { itemId: "x" }],
      ["queue:skip", {}],
      ["queue:shuffle", {}],
      ["sync:play", {}],
      ["sync:pause", {}],
      ["sync:seek", { time: 5 }],
      ["sync:set_speed", { speed: 2 }],
      [
        "sync:host_state",
        { playing: true, currentTime: 1, playbackRate: 1, timestamp: 1 },
      ],
      ["queue:meta", { itemId: "x", duration: 4 }],
      ["room:set_status", { status: "afk" }],
      ["room:request_control", {}],
    ] as const)
      await ann.send(C(event), payload);
    await ann.send("safety:slowmode:tube:set", { seconds: 30 });
    await host.send(C("room:request_control"), {});
    await host.send(C("room:create_invite"), { expiresIn: "1h", maxUses: 3 });
    await host.send(C("room:set_leader"), { targetUserId: id("ann") });
    await ann.send(C("sync:play"), {});
    await ann.send(C("room:set_leader"), { targetUserId: id("bob") });
    await host.send(C("room:set_leader"), { targetUserId: "tc-nobody" });
    await host.send(C("room:transfer_host"), { targetUserId: id("ann") });
    await host.send(C("room:kick"), { targetUserId: id("ann") });
    await ann.send(C("room:kick"), { targetUserId: id("ann") });
    await ann.send(C("room:ban"), { targetUserId: id("ann") });
    await ann.send(C("room:ban"), { targetUserId: id("bob"), reason: "spam" });
    await ann.send(C("room:ban"), { targetUserId: id("bob") });
    await bob.send(C("room:join"), { roomId: shared.room });
    await ann.send(C("room:unban"), { targetUserId: id("cat") });
    await ann.send(C("room:unban"), { targetUserId: id("bob") });
    await bob.send(C("room:join"), { roomId: shared.room });
    await ann.send(C("room:kick"), { targetUserId: id("bob") });
    await ann.send(C("room:leave"), {});
    await host.send(C("room:update_settings"), {
      settings: { loopQueue: true },
    });
  },

  async queue() {
    const { host, ann, bob } = await party();
    await host.send(C("room:update_settings"), {
      settings: { allowMemberQueue: false, autoPlay: false },
    });
    await ann.send(C("queue:add"), { url: yt("one") });
    await ann.send(C("queue:add_playlist"), { playlistId: "cplaylistann12" });
    await host.send(C("room:update_settings"), {
      settings: { allowMemberQueue: true, autoPlay: true },
    });
    await ann.send(C("queue:add"), { url: ` ${yt("one")}&t=1m30s ` });
    await ann.send(C("queue:add"), {
      url: "https://youtu.be/two_xxxxxxx",
      title: "Named",
    });
    await bob.send(C("queue:add"), {
      url: "https://v.test/film%20night.mp4#t=10",
    });
    await bob.send(C("queue:add"), { url: "https://www.twitch.tv/somebody" });
    await bob.send(C("queue:add"), { url: "http://127.0.0.1:1/secret" });
    await bob.send(C("queue:add"), { url: "http://localhost/x" });
    await bob.send(C("queue:add"), { url: "http://[::1]/x" });
    await bob.send(C("queue:add"), { url: "javascript:alert(1)" });
    await bob.send(C("queue:add"), { url: "not a url" });
    await host.send(C("queue:add_playlist"), { playlistId: "cplaylisthost1" });
    await host.send(C("queue:add_playlist"), { playlistId: "cplaylistann12" });
    await host.send(C("queue:add_playlist"), { playlistId: "cplaylistblock" });
    await bob.send(C("queue:add_playlist"), { playlistId: "cplaylisthost1" });
    const [a, b, c] = shared.items as [string, string, string];
    await host.send(C("queue:meta"), {
      itemId: a,
      duration: 212,
      title: "Real title",
      live: false,
    });
    await host.send(C("queue:meta"), {
      itemId: b,
      duration: 99.5,
      title: "Half",
    });
    await host.send(C("queue:meta"), { itemId: a, live: true });
    await host.send(C("queue:meta"), { itemId: a, live: false });
    await ann.send(C("queue:remove"), { itemId: c });
    await bob.send(C("queue:remove"), { itemId: c });
    await host.send(C("queue:reorder"), {
      itemId: shared.items[4],
      newPosition: 0,
    });
    await host.send(C("queue:reorder"), { itemId: "nothing", newPosition: 1 });
    await host.send(C("queue:play_item"), { itemId: b });
    await ann.send(C("queue:vote"), { itemId: a });
    await host.send(C("room:update_settings"), {
      settings: {
        queueVoting: true,
        autoSortByVotes: true,
        allowMemberSkip: false,
      },
    });
    await ann.send(C("queue:vote"), { itemId: "nothing" });
    await ann.send(C("queue:vote"), { itemId: shared.items[5] });
    await bob.send(C("queue:vote"), { itemId: shared.items[5] });
    await ann.send(C("queue:vote"), { itemId: shared.items[5] });
    await ann.send(C("queue:vote_skip"), {});
    await host.send(C("room:update_settings"), {
      settings: { allowMemberSkip: true },
    });
    await ann.send(C("queue:vote_skip"), {});
    await bob.send(C("queue:vote_skip"), {});
    await host.send(C("queue:skip"), { itemId: "stale" });
    await host.send(C("queue:skip"), {});
    await host.send(C("queue:remove"), { itemId: b });
    await host.send(C("sync:request"), {});
    await host.send(C("room:update_settings"), {
      settings: { loopQueue: true },
    });
    for (let i = 0; i < 9; i++) await host.send(C("queue:skip"), {});
    await ann.send(C("reaction:send"), { emoji: "🎉" });
  },

  async chat() {
    const { host, ann, bob } = await party();
    const gag = await connect("gag");
    await gag.send(C("room:join"), { roomId: shared.room });
    await gag.send(C("room:chat"), { content: "let me speak" });
    await ann.send(C("room:chat"), {
      content: "  <script>\"hi\" & 'bye'</script>  ",
      mentions: [id("bob"), "stranger"],
      timestamp: 12.5,
    });
    await ann.send(C("room:chat"), { content: "<>&" });
    await ann.send(C("room:chat"), { content: "   " });
    await bob.send(C("room:chat"), {
      content: "a reply",
      replyToId: shared.messages[0],
    });
    await bob.send(C("room:chat"), {
      content: "to nothing",
      replyToId: "nothing",
    });
    await ann.send(C("chat:typing"), {});
    await bob.send(C("chat:react"), {
      messageId: shared.messages[0],
      emoji: "👍",
    });
    await ann.send(C("chat:react"), {
      messageId: shared.messages[0],
      emoji: "🔥",
    });
    await bob.send(C("chat:react"), {
      messageId: shared.messages[0],
      emoji: "👍",
    });
    await bob.send(C("chat:react"), { messageId: "nothing", emoji: "👍" });
    await bob.send(C("chat:react"), {
      messageId: shared.messages[0],
      emoji: "x",
    });
    await host.send(C("chat:pin"), { messageId: "nothing" });
    await host.send(C("chat:pin"), { messageId: shared.messages[0] });
    await host.send("safety:slowmode:tube:set", { seconds: 7 });
    await host.send("safety:slowmode:tube:set", { seconds: 60 });
    await ann.send(C("room:chat"), { content: "first" });
    await ann.send(C("room:chat"), { content: "too soon" });
    await host.send(C("room:chat"), { content: "hosts are exempt" });
    await host.send(C("room:chat"), { content: "twice" });
    // What the web tier says.
    await redis.publish(
      "rmhtube:chat:removed",
      JSON.stringify({ roomId: shared.room, messageId: shared.messages[0] }),
    );
    await quiet(400);
    await redis.publish(
      "rmhtube:member:erased",
      JSON.stringify({ userId: id("bob") }),
    );
    await quiet(400);
    const cat = await connect("cat");
    await cat.send(C("room:join"), { roomId: shared.room });
    await cat.send(C("reaction:send"), { emoji: "🎉" });
    await redis.publish(
      "rmhtube:room:closed",
      JSON.stringify({ roomId: shared.room }),
    );
    await quiet(400);
    await ann.send(C("room:chat"), { content: "anyone?" });
    await ann.send(C("room:join"), { roomId: shared.room });
  },

  async subtitles() {
    const { host, ann, bob } = await party();
    await ann.send(C("queue:add"), { url: yt("sub") });
    const item = shared.items[0]!;
    const cues = [
      { start: 0, end: 900.4, text: "<i>one</i> &amp; two" },
      { start: 1000, end: 2000, text: "three" },
    ];
    await bob.send(C("subtitle:add"), { itemId: item, label: "Bob", cues });
    await ann.send(C("subtitle:add"), { itemId: "nothing", label: "x", cues });
    await ann.send(C("subtitle:add"), { itemId: item, label: "   ", cues });
    await ann.send(C("subtitle:add"), {
      itemId: item,
      label: "x",
      lang: "!!",
      cues,
    });
    await ann.send(C("subtitle:add"), {
      itemId: item,
      label: "x",
      cues: [cues[1], cues[0]],
    });
    await ann.send(C("subtitle:add"), {
      itemId: item,
      label: " English  text ",
      lang: "EN-us",
      cues,
    });
    await host.send(C("subtitle:add"), {
      itemId: item,
      label: "english TEXT",
      cues,
    });
    await host.send(C("subtitle:add"), {
      itemId: item,
      label: "Two",
      lang: "",
      cues,
    });
    await host.send(C("subtitle:add"), { itemId: item, label: "Three", cues });
    await ann.send(C("subtitle:add"), { itemId: item, label: "Four", cues });
    await quiet(400);
    await bob.send(C("subtitle:remove"), { subtitleId: shared.subtitles[0] });
    await host.send(C("subtitle:remove"), { subtitleId: "nothing" });
    await ann.send(C("subtitle:remove"), { subtitleId: shared.subtitles[1] });
    await ann.send(C("subtitle:remove"), { subtitleId: shared.subtitles[0] });
    await quiet(400);
    await host.send(C("queue:meta"), { itemId: item, live: true });
    await ann.send(C("subtitle:add"), { itemId: item, label: "Late", cues });
    await quiet(400);
  },

  async party() {
    const { host, ann, bob } = await party();
    await host.send(C("queue:add"), { url: "https://v.test/heat.mp4" });
    await ann.send(C("party:sync"), {});
    await host.send(C("party:predict_open"), { question: "  Will he?  " });
    await host.send(C("party:predict_open"), { question: "Another" });
    await ann.send(C("party:predict_pick"), { choice: "yes", points: 60 });
    await ann.send(C("party:predict_pick"), { choice: "no", points: 1 });
    await bob.send(C("party:predict_pick"), { choice: "no", points: 101 });
    await bob.send(C("party:predict_pick"), { choice: "no", points: 33 });
    await host.send(C("party:predict_resolve"), { outcome: "yes" });
    await host.send(C("party:predict_resolve"), { outcome: "no" });
    await host.send(C("party:bingo_start"), {
      pool: Array.from({ length: 24 }, () => "same"),
    });
    await host.send(C("party:bingo_start"), {
      pool: Array.from({ length: 24 }, (_, i) => ` s${i} `),
    });
    await ann.send(C("party:bingo_claim"), {});
    for (let i = 0; i < 24; i++)
      await host.send(C("party:bingo_call"), { square: `s${i}` });
    await host.send(C("party:bingo_call"), { square: "s3" });
    await host.send(C("party:bingo_call"), { square: "not there" });
    await ann.send(C("party:bingo_claim"), {});
    await bob.send(C("party:bingo_claim"), {});
    await host.send(C("party:bingo_end"), {});
    await ann.send(C("reaction:send"), { emoji: "🎉" });
    await ann.send(C("reaction:send"), { emoji: "🎉" });
    await bob.send(C("reaction:send"), { emoji: "🔥" });
    await host.send(C("sync:seek"), { time: 500 });
    await host.send(C("sync:seek"), { time: 100 });
    await ann.send(C("sync:seek"), { time: 30 });
  },

  async sync() {
    const { host, ann, bob } = await party();
    await host.send(C("queue:add"), { url: "https://v.test/sync.mp4" });
    const now = () => Date.now();
    await host.send(C("sync:host_state"), {
      playing: true,
      currentTime: 3,
      playbackRate: 1,
      timestamp: now(),
    });
    await host.send(C("sync:host_state"), {
      playing: true,
      currentTime: 4,
      playbackRate: 1,
      timestamp: now(),
    });
    await host.send(C("sync:host_state"), {
      playing: true,
      currentTime: 9,
      playbackRate: 1,
      timestamp: now() - 100_000,
      stalled: true,
    });
    await host.send(C("sync:play"), { time: 20 });
    await ann.send(C("sync:stall"), { stalled: true });
    await bob.send(C("sync:stall"), { stalled: true });
    await host.send(C("sync:host_state"), {
      playing: true,
      currentTime: 21,
      playbackRate: 1,
      timestamp: now(),
    });
    await ann.send(C("sync:stall"), { stalled: false });
    await bob.send(C("sync:stall"), { stalled: false });
    await ann.send(C("sync:stall"), { stalled: true });
    await host.send(C("sync:play"), {});
    await ann.send(C("sync:stall"), { stalled: true });
    await host.send(C("sync:pause"), { time: 30 });
    await host.send(C("sync:set_speed"), { speed: 1.5 });
    await host.send(C("sync:seek"), { time: 40 });
    await ann.send(C("sync:request"), {});
    await host.send(C("sync:host_state"), {
      playing: true,
      currentTime: 0,
      playbackRate: 1,
      timestamp: now(),
      live: true,
    });
    await host.send(C("sync:seek"), { time: 7 });
    await ann.send(C("room:set_status"), { status: "brb" });
    await ann.send(C("room:request_control"), {});
  },

  async leaving() {
    const { host, ann, bob } = await party();
    await host.send(C("queue:add"), { url: yt("leave") });
    await ann.send(C("room:chat"), { content: "kept" });
    // The leader drops: control moves, and comes back with them.
    host.socket.io.engine.close();
    await sleep(800);
    await quiet();
    await ann.send(C("sync:play"), {});
    const again = await connect("host");
    await quiet(300);
    // Gone for good: the host passes to the longest in the room.
    again.socket.io.engine.close();
    await sleep(2400);
    await quiet();
    await bob.send(C("room:browse"), {});
    bob.socket.disconnect();
    await sleep(2400);
    await quiet();
    await ann.send(C("room:leave"), {});
    const cat = await connect("cat");
    await cat.send(C("room:join"), { roomId: shared.room });
  },

  /** What is answered without a socket. */
  async http() {
    const ask = async (path: string, init?: RequestInit) => {
      const r = await fetch(`${URL_}${path}`, init);
      const headers = [
        "content-type",
        "access-control-allow-origin",
        "access-control-allow-credentials",
        "access-control-allow-methods",
        "access-control-allow-headers",
      ];
      let body = await r.text();
      body = body
        .replace(/"sid":"[^"]+"/, '"sid":S')
        .replace(/"uptime":[\d.]+/, '"uptime":U');
      // The order of an object's keys says nothing.
      const read = () =>
        JSON.parse(
          body.replace(/^0(?=\{)/, "").replace(/:([SU])(?=[,}])/g, ':"$1"'),
        ) as object;
      const shown = path.startsWith("/internal")
        ? Object.keys(read()).sort()
        : r.status === 404
          ? ""
          : /^0?\{/.test(body)
            ? read()
            : body;
      note(
        "http",
        `${init?.method ?? "GET"} ${path.replace(/sid=[\w-]{20}/, "sid=S")}`,
        [
          r.status,
          headers.map((h) =>
            path.startsWith("/rmhtube-ws") ? r.headers.get(h) : null,
          ),
          shown,
        ],
      );
    };
    await ask("/health");
    await ask("/health?x=1");
    await ask("/nothing");
    await ask("/internal/metrics");
    await ask("/rmhtube-ws/?EIO=4&transport=polling");
    await ask("/rmhtube-ws/?EIO=3&transport=polling");
    await ask("/rmhtube-ws/?EIO=4&transport=carrier");
    await ask("/rmhtube-ws/?EIO=4&transport=polling&sid=nobody");
    await ask("/rmhtube-ws/?EIO=4&transport=polling", {
      method: "OPTIONS",
      headers: {
        origin: "http://elsewhere.test",
        "access-control-request-headers": "x-a",
      },
    });
    await ask("/rmhtube-ws/?EIO=4&transport=polling", {
      method: "POST",
      body: "40",
    });
    // Past the largest message.
    const opened = await (
      await fetch(`${URL_}/rmhtube-ws/?EIO=4&transport=polling`)
    ).text();
    const sid = JSON.parse(opened.slice(1)).sid as string;
    const sent = await fetch(
      `${URL_}/rmhtube-ws/?EIO=4&transport=polling&sid=${sid}`,
      { method: "POST", body: `40${"x".repeat(1_100_000)}` },
    ).then(
      (r) => r.status,
      () => "cut",
    );
    note("http", "too large", sent === "cut" ? 413 : sent);
  },

  /** A session taken away reaches an open socket on an event after a minute. */
  async revoked() {
    const ann = await connect("ann");
    const bob = await connect("bob");
    const host = await connect("host");
    await db.query('DELETE FROM "session" WHERE "userId" = $1', [id("ann")]);
    await db.query('UPDATE "user" SET "bannedUntil" = $2 WHERE "id" = $1', [
      id("bob"),
      new Date(Date.now() + 86_400_000),
    ]);
    await ann.send(C("sync:ping"), { clientTime: 1 });
    await sleep(61_000);
    await ann.send(C("sync:ping"), { clientTime: 2 });
    await bob.send(C("sync:ping"), { clientTime: 3 });
    await host.send(C("sync:ping"), { clientTime: 4 });
    await quiet(500);
    await ann.send(C("sync:ping"), { clientTime: 5 });
    await connect("ann");
    await connect("bob");
  },

  async recovery() {
    const { host, ann } = await party();
    await host.send(C("room:chat"), { content: "before" });
    const socket = ann.socket;
    socket.io.engine.close();
    await sleep(100);
    await host.send(C("room:chat"), { content: "while away" });
    socket.connect();
    await quiet(500);
    note(
      "ann",
      "recovered",
      (socket as Socket & { recovered: boolean }).recovered,
    );
  },

  /**
   * Put out while away. Node restores the socket to the room it was in, so a banned member hears the room again
   * (a fault of the TypeScript's, checked for below); the Rust hub restores a room only to somebody still in it.
   */
  async bannedAway() {
    const { host, ann } = await party();
    await host.send(C("room:chat"), { content: "before" });
    const socket = ann.socket;
    socket.io.engine.close();
    await sleep(100);
    await host.send(C("room:ban"), { targetUserId: id("ann") });
    await host.send(C("room:chat"), { content: "not for her" });
    socket.connect();
    await quiet(500);
  },
};

/** Run after the others: what a new process reads back. */
const restart = {
  before: async () => {
    const { host, ann } = await party();
    await host.send(C("room:update_settings"), {
      settings: {
        queueVoting: true,
        loopQueue: true,
        customReactions: ["1", "2", "3", "4"],
      },
    });
    await ann.send(C("queue:add"), { url: yt("again") });
    await ann.send(C("queue:add"), { url: "https://v.test/two.mp4#t=30" });
    await host.send(C("subtitle:add"), {
      itemId: shared.items[0],
      label: "En",
      cues: [{ start: 0, end: 5, text: "x" }],
    });
    await ann.send(C("room:chat"), { content: "remember me" });
    await host.send(C("room:chat"), {
      content: "and me",
      replyToId: shared.messages[0],
    });
  },
  after: async () => {
    const host = await connect("host");
    const bob = await connect("bob");
    await bob.send(C("room:join"), { roomId: shared.room });
    await quiet(300);
    await host.send(C("queue:skip"), {});
    await bob.send(C("room:join"), { roomId: shared.room });
  },
};

// ─── What was written ───────────────────────────────────────────

async function rows(): Promise<Record<string, unknown[]>> {
  const read = async (sql: string) => (await db.query(sql)).rows;
  return {
    rooms: await read(
      `SELECT "id","name","hostId","isPublic","password","maxMembers","allowMemberQueue","allowMemberSkip","autoPlay","queueVoting","autoSortByVotes","loopQueue","customReactions","waitForSlowPeers", ("closedAt" IS NOT NULL) AS closed, ("moderatedAt" IS NOT NULL) AS moderated, abs(extract(epoch from ("updatedAt" - (now() at time zone 'utc')))) < 3600 AS fresh FROM "rmhtube_room" ORDER BY "createdAt", "id"`,
    ),
    members: await read(
      `SELECT "roomId","userId",("leftAt" IS NOT NULL) AS "left" FROM "rmhtube_room_member" m ORDER BY "userId", (SELECT r."createdAt" FROM "rmhtube_room" r WHERE r."id" = m."roomId")`,
    ),
    queue: await read(
      `SELECT "id","roomId","url","mediaType","title","duration","thumbnailUrl","addedById","addedByName","position",("playedAt" IS NOT NULL) AS played FROM "rmhtube_queue_item" ORDER BY "url","position","title"`,
    ),
    chat: await read(
      `SELECT "id","roomId","userId","userName","content","replyToId" FROM "rmhtube_chat_message" ORDER BY "createdAt","content"`,
    ),
    subtitles: await read(
      `SELECT "id","queueItemId","roomId","addedById","label","lang","cues","cueCount" FROM "rmhtube_subtitle" ORDER BY "label"`,
    ),
    heat: await read(
      `SELECT * FROM "rmhtube_heat_bucket" ORDER BY "mediaUrl","bucket"`,
    ),
    stats: await read(
      `SELECT "userId","totalWatchTimeMinutes","videosWatched","roomsCreated","roomsJoined","messagesSent","reactionsUsed","paused" FROM "rmhtube_user_stats" ORDER BY "userId"`,
    ),
  };
}

// ─── Comparing ──────────────────────────────────────────────────

const TIMES = new Set([
  "createdAt",
  "addedAt",
  "timestamp",
  "updatedAt",
  "since",
  "bannedAt",
  "serverTime",
  "expiresAt",
  "uptime",
]);
const IDS = new Set([
  "id",
  "roomId",
  "itemId",
  "messageId",
  "replyToId",
  "queueItemId",
  "subtitleId",
  "code",
  "seed",
]);

/** Names what each side made up in the order it was first seen, and drops the moment it happened. */
function normalise(
  value: unknown,
  names: Map<string, string>,
  key = "",
): unknown {
  if (typeof value === "string") {
    if (
      IDS.has(key) &&
      !value.startsWith("tc-") &&
      !value.startsWith("cplaylist") &&
      !["NOSUCH", "GONE22", "nothing", "stale", "x"].includes(value)
    ) {
      if (!names.has(value)) names.set(value, `#${names.size + 1}`);
      return names.get(value);
    }
    return names.get(value) ?? value;
  }
  if (typeof value === "number") {
    // A time of the clock, but not a position in a video.
    if (TIMES.has(key) && value > 1e11) return "T";
    // How much of a cooldown is left depends on the moment.
    if (key === "retryInMs" && value > 0) return "R";
    if (key === "currentTime") return Math.round(value);
    return value;
  }
  if (Array.isArray(value)) {
    const list = value.map((v) => normalise(v, names, key));
    // Members read back from the database come in no order, in Node's query as in this one.
    if (key === "members")
      list.sort((a, b) =>
        String((a as { userId: string }).userId).localeCompare(
          String((b as { userId: string }).userId),
        ),
      );
    return list;
  }
  if (value && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value).map(([k, v]) => [k, normalise(v, names, k)]),
    );
  }
  return value;
}

interface Result {
  heard: Record<string, unknown[]>;
  rows: unknown;
  exit: number | null;
}

/** Each client's own order is what it sees; between clients the order is the network's. */
function collect(names: Map<string, string>): Record<string, unknown[]> {
  const by: Record<string, unknown[]> = {};
  for (const [who, event, payload, extra] of heard)
    (by[who] ??= []).push(normalise([event, payload ?? null, extra], names));
  return by;
}

async function run(kind: Kind, name: string): Promise<Result> {
  await seed();
  heard = [];
  peers.length = 0;
  Object.assign(shared, { room: "", items: [], messages: [], subtitles: [] });
  let server = await start(kind);
  if (name === "restart") {
    await restart.before();
    peers.forEach((p) => p.socket.disconnect());
    await sleep(200);
    await stop(server);
    server = await start(kind);
    await restart.after();
  } else {
    await scenarios[name]!();
  }
  await quiet(300);
  const before = heard.length;
  // The way down writes what is held. What the clients hear of it is that they were cut off.
  const exit = await stop(server);
  await sleep(200);
  heard.length = before;
  peers.forEach((p) => p.socket.close());
  const names = new Map<string, string>();
  return { heard: collect(names), rows: normalise(await rows(), names), exit };
}

function firstDifference(a: unknown, b: unknown, path = ""): string | null {
  if (isDeepStrictEqual(a, b)) return null;
  if (a && b && typeof a === "object" && typeof b === "object") {
    for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const found = firstDifference(
        (a as never)[key],
        (b as never)[key],
        `${path}.${key}`,
      );
      if (found) return found;
    }
  }
  return `${path}\n    node: ${JSON.stringify(a)?.slice(0, 600)}\n    rust: ${JSON.stringify(b)?.slice(0, 600)}`;
}

async function main() {
  await db.connect();
  let failed = 0;
  for (const name of [...Object.keys(scenarios), "restart"]) {
    if (only && name !== only) continue;
    logs = "";
    const node = await run("node", name);
    logs = "";
    const rust = await run("rust", name);
    if (name === "bannedAway") {
      const hears = (r: Result) =>
        JSON.stringify(r.heard.ann).includes("not for her");
      console.log(
        `${hears(rust) ? "DIFFERS" : "same"}  ${name}: the banned hear the room in Node: ${hears(node)}, in Rust: ${hears(rust)}`,
      );
      if (hears(rust)) failed++;
      continue;
    }
    const difference = firstDifference(node, rust);
    if (process.env.DUMP)
      for (const [k, r] of [
        ["node", node],
        ["rust", rust],
      ] as const)
        console.log(k, JSON.stringify(r.heard[process.env.DUMP]));
    const count = Object.values(node.heard).reduce(
      (n, list) => n + list.length,
      0,
    );
    console.log(
      `${difference ? "DIFFERS" : "same"}  ${name} (${count} messages heard)`,
    );
    if (difference) {
      failed++;
      console.log(`  ${difference}`);
      if (process.env.SHOW_LOGS) console.log(logs.slice(-3000));
    }
  }
  await seed();
  await db.end();
  redis.disconnect();
  process.exit(failed ? 1 : 0);
}

void main();
