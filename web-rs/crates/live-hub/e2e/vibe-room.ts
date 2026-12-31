// The vibe room's script against both hubs, with Discord sign-in and the instance check against a stand-in for
// discord.com here: Node's `fetch` is turned to it by a preload, the Rust hub by `DISCORD_API_BASE_TEST`.
// Takes over two minutes: an open socket's link is read again after one.
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import {
  compare,
  db,
  seedPeople,
  sleep,
  type Client,
  type Connect,
} from "./harness";

const APP = "424242";

/** Who `/oauth2/@me` says each token is: `[discord id, what differs]`. */
type User = Record<string, unknown>;
const USERS: Record<string, User> = {
  guest: {
    id: "111",
    username: "gus",
    global_name: '  Gus <&> "G" ',
    avatar: null,
    discriminator: "0",
  },
  legacy: {
    id: "112",
    username: "a-name-that-is-much-longer-than-thirty-two-letters",
    global_name: null,
    discriminator: "1234",
  },
  pictured: { id: "113", username: "pia", avatar: "abc" },
  nameless: { id: "114" },
  unnumbered: { id: "not-a-number", username: "n" },
  linked: { id: "222", username: "disc-carol" },
  pictures: { id: "333", username: "disc-dave", avatar: "zzz" },
  banned: { id: "444", username: "disc-erin" },
  lapsed: { id: "555", username: "disc-bob" },
  stranger: { id: "666", username: "sam" },
  short: { id: "777", username: "shorty" },
};
/** Answers that are no sign-in. */
const REFUSED = [
  "bad",
  "forbidden",
  "broken",
  "slowdown",
  "garbled",
  "elsewhere",
  "noapp",
  "expired",
  "undated",
  "nodate",
  "nobody",
  "noid",
];
const STATUS: Record<string, number> = {
  bad: 401,
  forbidden: 403,
  broken: 500,
  slowdown: 429,
};

let calls: string[] = [];
let born = Date.now();
let lateAsked = 0;

const discord = createServer((req, res) => {
  const auth = req.headers.authorization ?? "";
  const url = req.url ?? "";
  calls.push(
    url === "/oauth2/@me"
      ? "me"
      : `${url} ${auth === "Bot bot-secret" ? "bot" : "NOT-BOT"}`,
  );
  const say = (status: number, body: unknown) => {
    res.writeHead(status, { "content-type": "application/json" });
    res.end(typeof body === "string" ? body : JSON.stringify(body));
  };
  if (url === "/oauth2/@me") {
    const token = auth.replace(/^Bearer /, "");
    if (STATUS[token]) return say(STATUS[token], {});
    if (token === "garbled") return say(200, "<html>");
    const many = /^many-(\d+)$/.exec(token);
    const user = many
      ? { id: `9000${many[1]}`, username: token }
      : (USERS[token] ?? (REFUSED.includes(token) ? { id: "888" } : null));
    if (!user) return say(401, {});
    const at = (ms: number) =>
      new Date(ms).toISOString().replace("Z", "000+00:00");
    return say(200, {
      application:
        token === "noapp"
          ? undefined
          : { id: token === "elsewhere" ? "1" : APP },
      expires:
        token === "nodate"
          ? undefined
          : token === "undated"
            ? "soon"
            : token === "expired"
              ? at(born - 1000)
              : token === "short"
                ? at(born + 1500)
                : at(born + 3_600_000),
      user:
        token === "nobody"
          ? undefined
          : token === "noid"
            ? { username: "x" }
            : user,
    });
  }
  const instance = url.replace(`/applications/${APP}/activity-instances/`, "");
  const everyone = Object.values(USERS)
    .map((u) => u.id)
    .filter((id) => id !== "666");
  if (instance === "in" || instance === "in2")
    return say(200, { users: [...everyone, 7, "90001"] });
  if (instance === "out") return say(200, { users: ["1"] });
  if (instance === "late")
    return say(200, { users: lateAsked++ ? ["111"] : [] });
  const status = (
    {
      broken: 500,
      forbidden: 403,
      denied: 401,
      limited: 429,
      teapot: 418,
    } as Record<string, number>
  )[instance];
  if (status) return say(status, {});
  if (instance === "garbled") return say(200, "<html>");
  if (instance === "nolist") return say(200, {});
  return say(404, {});
});

/** Node's side of the stand-in. */
const PRELOAD = `const f=globalThis.fetch;const d="https://discord.com/api/v10";globalThis.fetch=(i,o)=>{const u=String(i?.url??i);return u.startsWith(d)?f(process.env.DISCORD_API_BASE_TEST+u.slice(d.length),o):f(i,o)}`;

async function seed() {
  calls = [];
  born = Date.now();
  lateAsked = 0;
  await seedPeople();
  const links = { carol: "222", dave: "333", erin: "444", bob: "555" };
  for (const [name, id] of Object.entries(links)) {
    await db.query(
      `insert into "account" (id, "userId", "accountId", "providerId", "updatedAt") values ($1, $2, $3, 'discord', now())`,
      [`a-${name}`, name, id],
    );
  }
  await db.query(
    `update "user" set image = 'https://img.test/dave.png' where id = 'dave'`,
  );
  await db.query(
    `update "user" set "bannedUntil" = now() + interval '1 day' where id = 'erin'`,
  );
  await db.query(
    `update "user" set "bannedUntil" = now() - interval '1 day' where id = 'bob'`,
  );
  await db.query(
    `insert into "vibe_page" (id, slug, title, prompt, "ownerId", status, "updatedAt", html, "conversationHistory")
     values ('v1', 'ready-one', 'A', 'p', 'alice', 'ready', now(), 'x', '[]'), ('v2', 'draft-one', 'B', 'p', 'alice', 'draft', now(), 'x', '[]')`,
  );
}

/** Joins and returns what was said back to it. */
async function join(c: Client, instanceId: string): Promise<unknown> {
  const from = c.heard.length;
  c.socket.emit("vibe:room:join", { instanceId });
  for (let i = 0; i < 400 && c.heard.length === from; i++) await sleep(10);
  return c.heard[from]?.slice(0, 2) ?? "nothing";
}

/** Signs in, asks to join an instance, and goes: what was answered and how often Discord was asked. */
async function probe(
  connect: Connect,
  token: string,
  address: string,
  instance = "in",
  session: string | null = null,
) {
  const before = calls.length;
  const c = await connect(
    session,
    { discordToken: token },
    { "x-forwarded-for": `6.6.6.6, ${address}` },
  );
  const answer = await join(c, instance);
  c.socket.close();
  await sleep(30);
  return { token, instance, answer, calls: calls.slice(before) };
}

async function signIns(connect: Connect) {
  const told: unknown[] = [];
  let address = 0;
  const next = () => `10.0.${address >> 8}.${++address % 256}`;
  // Each twice: what is remembered makes no second call.
  for (const token of [
    ...Object.keys(USERS).filter((t) => t !== "short"),
    ...REFUSED,
    "unknown-token",
    "not a token",
    "x".repeat(129),
  ]) {
    told.push(
      await probe(connect, token, next()),
      await probe(connect, token, next()),
    );
  }
  told.push(await probe(connect, "short", next()));
  await sleep(Math.max(0, born + 1700 - Date.now()));
  told.push(await probe(connect, "short", next()));
  // A session wins over a Discord token; a session that is none does not.
  told.push(await probe(connect, "linked", next(), "in", "alice"));
  told.push(
    await probe(connect, "stranger", next(), "in", "nobody-by-this-name"),
  );
  told.push(await probe(connect, "linked", next(), "missing", "alice"));
  // Thirty unseen tokens a minute from one address, an IPv6 /64 being one.
  const many: unknown[] = [];
  for (let i = 1; i <= 32; i++)
    many.push(
      (await probe(connect, `many-${i}`, `2001:db8:1:2::${i}`)).calls.length,
    );
  told.push(
    many,
    await probe(connect, "many-33", "2001:db8:1:3::1"),
    await probe(connect, "many-1", "2001:db8:1:2::1"),
  );
  return told;
}

async function instances(connect: Connect) {
  const told: unknown[] = [];
  let address = 0;
  const who = (token: string) =>
    connect(
      null,
      { discordToken: token },
      { "x-forwarded-for": `10.9.0.${++address}` },
    );
  const ask = async (c: Client, instance: string) => {
    const before = calls.length;
    const answer = await join(c, instance);
    // What the others are told of it is in before the next is asked.
    await sleep(80);
    told.push({ instance, answer, calls: calls.slice(before) });
  };
  const [g, p, s] = [
    await who("guest"),
    await who("pictured"),
    await who("stranger"),
  ];
  for (const i of [
    "out",
    "out",
    "missing",
    "missing",
    "broken",
    "broken",
    "forbidden",
    "denied",
    "limited",
    "teapot",
    "teapot",
    "garbled",
    "nolist",
  ]) {
    await ask(g, i);
  }
  await ask(g, "in2");
  await ask(g, "in2");
  await ask(p, "in2");
  await ask(s, "in2");
  await ask(s, "late");
  await ask(g, "late");
  await sleep(5200);
  await ask(g, "late");
  await ask(s, "in2");
  // Twenty lookups a minute each; what is already known costs none.
  // The same user on a second socket, so the budget is met and not the socket's own limit on joins.
  for (let i = 1; i <= 12; i++) await ask(s, `made-up-${i}`);
  const s2 = await who("stranger");
  for (let i = 13; i <= 22; i++) await ask(s2, `made-up-${i}`);
  await ask(s2, "broken");
  await ask(s2, "in2");
  for (const c of [g, p, s, s2]) c.socket.close();
  await sleep(100);
  return told;
}

/** A link removed, or a ban, reaches an open socket within a minute or so. */
async function revoked(connect: Connect) {
  const clients = [];
  for (const [i, token] of [
    "linked",
    "pictures",
    "lapsed",
    "guest",
  ].entries()) {
    const c = await connect(
      null,
      { discordToken: token },
      { "x-forwarded-for": `10.8.0.${i}` },
    );
    const gone: string[] = [];
    c.socket.on("disconnect", (reason) => gone.push(reason));
    clients.push({ token, c, gone });
  }
  await db.query(`delete from "account" where id = 'a-carol'`);
  await db.query(
    `update "user" set "bannedUntil" = now() + interval '1 day' where id = 'dave'`,
  );
  await sleep(61_000);
  for (const { c } of clients) c.socket.emit("vibe:room:leave");
  await sleep(1000);
  return clients.map(({ token, c, gone }) => {
    c.socket.close();
    return {
      token,
      gone: gone.filter((reason) => reason !== "io client disconnect"),
    };
  });
}

/** Past three hundred refusals in a minute, no unseen token is asked about. */
async function spent(connect: Connect) {
  const before = calls.length;
  for (let i = 0; i < 310; i++) {
    const c = await connect(
      null,
      { discordToken: `junk-${i}` },
      { "x-forwarded-for": `10.7.${i >> 8}.${i % 256}` },
    );
    c.socket.close();
  }
  const asked = calls.length - before;
  return [asked, await probe(connect, "many-500", "10.6.0.1")];
}

const sids = new Map<string, string>();

await new Promise<void>((done) => discord.listen(0, "127.0.0.1", done));
discord.unref();
Object.assign(process.env, {
  DISCORD_API_BASE_TEST: `http://127.0.0.1:${(discord.address() as AddressInfo).port}`,
  DISCORD_ACTIVITY_CLIENT_ID: APP,
  DISCORD_ACTIVITY_BOT_TOKEN: "bot-secret",
  REDIS_CONNECTION_STRING: "",
  NODE_ENV: "test",
  NODE_OPTIONS: `--import data:text/javascript,${encodeURIComponent(PRELOAD)}`,
});

void compare(
  "vibe-room",
  seed,
  async (bare) => {
    sids.clear();
    // Every socket is named by its turn, since any of them may be told of any other.
    const connect: Connect = async (...args) => {
      const c = await bare(...args);
      sids.set(c.socket.id!, `S${sids.size}`);
      return c;
    };
    const who = async (name: string | null, as: string) => {
      const c = await connect(name);
      sids.set(c.socket.id!, as);
      return c;
    };
    const a = await who("alice", "A");
    const b = await who("bob", "B");
    const g = await who(null, "G");
    const say = (c: Client, event: string, data?: unknown) =>
      c.emit(`vibe:room:${event}`, data);
    await say(g, "join", { instanceId: "i1" });
    await say(a, "join", { instanceId: "no spaces" });
    await say(a, "join", null);
    await say(a, "send", { data: 1 });
    await say(a, "join", { instanceId: "i1" });
    await say(b, "join", { instanceId: "i1" });
    await say(b, "join", { instanceId: "i1" });
    await say(b, "select", { slug: "ready-one" });
    for (const slug of [
      "draft-one",
      "nothing",
      "bad slug",
      7,
      "ready-one",
      null,
      "ready-one",
    ])
      await say(a, "select", { slug });
    await say(a, "select", {});
    await say(b, "away");
    await say(b, "away");
    await say(b, "active");
    await say(b, "send", { data: { n: 1.5, big: 1e21, s: "é" } });
    await say(b, "send", {});
    await say(b, "send", { data: "x".repeat(2046) });
    await say(b, "send", { data: "x".repeat(2047) });
    await say(a, "join", { instanceId: "i2" });
    await say(a, "join", { instanceId: "i1" });
    await say(b, "leave");
    await say(b, "join", { instanceId: "i1" });
    a.socket.close();
    await sleep(200);
    for (let i = 0; i < 31; i++) b.socket.emit("vibe:room:leave");
    await sleep(300);
    // Without the offsets the Node hub adds for its connection recovery.
    const room = [a.heard, b.heard, g.heard].map((heard) =>
      heard.map((told) => told.slice(0, 2)),
    );
    return {
      room,
      signIns: await signIns(connect),
      instances: await instances(connect),
      revoked: await revoked(connect),
      spent: await spent(connect),
    };
  },
  (value) => JSON.parse(JSON.stringify(value), (_, v) => sids.get(v) ?? v),
);
