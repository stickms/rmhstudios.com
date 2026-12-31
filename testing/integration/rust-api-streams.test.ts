/**
 * The streams of events in Rust (web-rs/crates/api/src/endpoints/streams.rs) say what Node's say: both are opened, one
 * message is published on the channel both listen to, and what arrived must be the same.
 */
import Redis from "ioredis";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { BASE_URL, type Client, closeDb, db, signUp } from "./lib/client";

const NODE_URL = (() => {
  if (process.env.RUST_API_NODE) return process.env.RUST_API_NODE;
  const url = new URL(BASE_URL);
  url.port = String(Number(url.port || 80) + 10_000);
  return url.origin;
})();
const has = process.env.WEB_RS !== "0" && Boolean(process.env.REDIS_URL);
const redis = has ? new Redis(process.env.REDIS_URL!) : null;
const jar = (client: Client) =>
  Object.entries(client.cookies)
    .map(([name, value]) => `${name}=${value}`)
    .join("; ");

let addresses = 0;
const newAddress = () =>
  `198.19.${Math.floor(Math.random() * 250)}.${(addresses += 1)}`;

/** Opens a stream, publishes once it has begun, and reads until it has been quiet. */
async function hear(
  base: string,
  path: string,
  cookie: string,
  publish: () => Promise<unknown>,
) {
  const stop = new AbortController();
  const res = await fetch(base + path, {
    headers: { "x-forwarded-for": newAddress(), ...(cookie ? { cookie } : {}) },
    signal: stop.signal,
  });
  let text = "";
  const reading = (async () => {
    for await (const chunk of res.body!)
      text += Buffer.from(chunk).toString("utf8");
  })().catch(() => {});
  const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));
  await wait(700);
  await publish();
  await wait(700);
  stop.abort();
  await reading;
  return {
    isRust: (res.headers.get("server-timing") ?? "").startsWith("rust"),
    status: res.status,
    type: res.headers.get("content-type"),
    text,
  };
}

async function same(
  path: string,
  cookie: string,
  channel: string,
  message: unknown,
) {
  const publish = () => redis!.publish(channel, JSON.stringify(message));
  const node = await hear(NODE_URL, path, cookie, publish);
  const rust = await hear(BASE_URL, path, cookie, publish);
  expect(rust.isRust).toBe(true);
  expect({ ...rust, isRust: false }).toEqual(node);
  return rust.text;
}

let member = "";
let id = "";
beforeAll(async () => {
  if (!has) return;
  const user = await signUp("streams");
  id = user.id;
  member = jar(user.client);
}, 60_000);
afterAll(async () => {
  await redis?.quit();
  if (has) await closeDb();
});

describe.skipIf(!has)("the streams of events in Rust", () => {
  it("feed: a new post, and a mention for the reader alone", async () => {
    const post = {
      type: "rmhark.created",
      rmharkId: "p",
      payload: { id: "p", content: 'é "x" 🎈' },
      timestamp: "t",
      authorId: id,
    };
    expect(
      await same("/api/feed/stream", member, "rt:feed:created", post),
    ).toContain('"own":true');
    expect(
      await same("/api/feed/stream", "", "rt:feed:created", post),
    ).toContain('"own":false');
    await same("/api/feed/stream", member, `rt:feed:user:${id}`, {
      ...post,
      type: "notification.mention",
    });
  }, 30_000);

  it("messages: the count, typing, an edit and a reaction", async () => {
    for (const event of [
      {
        type: "typing",
        typing: { conversationId: "c", senderId: "s", isTyping: true },
      },
      { type: "message-edited", mutation: { messageId: "m", content: "" } },
      {
        type: "message-reaction",
        conversationId: "c",
        messageId: "m",
        reactions: [],
      },
      { type: "new-message", message: { id: "m", content: "hi" } },
      { type: "unread" },
    ])
      expect(
        await same("/api/messages/stream", member, `rt:msg:${id}`, event),
      ).toContain("event: unread");
  }, 60_000);

  it("group chats: members only", async () => {
    const chat = `rust-stream-${Date.now()}`;
    await db().query(`insert into chat (id, kind) values ($1, 'group')`, [
      chat,
    ]);
    const none = await same(
      `/api/group-chats/${chat}/stream`,
      member,
      `rt:group:${chat}`,
      { id: "m" },
    );
    expect(none).toContain("Not found");
    await db().query(
      `insert into chat_member (id, "chatId", "userId", slot) values ($1, $1, $2, 1)`,
      [chat, id],
    );
    for (const event of [
      { id: "m", content: "hi" },
      { type: "reaction", messageId: "m", reactions: [] },
      {
        type: "chat-update",
        update: { op: "group", change: "removed", userId: id },
      },
    ])
      await same(
        `/api/group-chats/${chat}/stream`,
        member,
        `rt:group:${chat}`,
        event,
      );
  }, 60_000);

  it("canvas, the debt counter and Med Schools' signal", async () => {
    await same("/api/canvas/stream?id=e", "", "rt:canvas:e", {
      pixels: [[1, 2, 3]],
    });
    await same("/api/canvas/stream", "", "rt:canvas:e", {});
    await same("/api/kaikai-debt/stream", "", "rt:kaikai-debt:global", {
      type: "entry.added",
      total: 1,
    });
    await same("/api/medschools/live/stream", "", "rt:medschools:live", {
      at: "now",
    });
  }, 60_000);

  it("an election's live chat", async () => {
    const msg = {
      id: "m",
      room: "2030-11-05",
      userId: "u",
      name: "n",
      handle: null,
      image: null,
      text: "t",
      at: 1,
    };
    await same(
      "/api/elections/chat/stream?cycle=2030",
      "",
      "rt:elections-chat:2030-11-05",
      { type: "msg", msg },
    );
    await same(
      "/api/elections/chat/stream?cycle=2030",
      "",
      "rt:elections-chat:2030-11-05",
      { type: "del", id: "m" },
    );
    await same(
      "/api/elections/chat/stream?cycle=nope",
      "",
      "rt:elections-chat:2030-11-05",
      {},
    );
  }, 60_000);
});
