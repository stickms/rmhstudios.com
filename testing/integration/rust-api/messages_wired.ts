/** The writes of direct messages that tell somebody else: `endpoints/messaging_writes.rs`. */
import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const at = ({ ids }: World, name: string) => `${ids.member}-mw-${name}`;

/** Members of these cases alone, so that what is put back is nobody else's. */
const PALS = Array.from({ length: 16 }, (_, n) => `p${n + 1}`);

const pals = (world: World) => PALS.map((name) => at(world, name));

async function seed(world: World) {
  const { db } = world;
  await people(
    db,
    PALS.map((name) => ({
      id: at(world, name),
      name: `Wired ${name}`,
      username: at(world, name),
    })),
  );
  const profile = (name: string, more: Record<string, unknown>) => ({
    id: at(world, name),
    userId: at(world, name),
    updatedAt: new Date(),
    ...more,
  });
  await put(db, "user_profile", [
    profile("p2", { dmPrivacy: "NONE", dmRequests: true }),
    profile("p3", { dmPrivacy: "NONE", dmRequests: false }),
    profile("p4", { dmPrivacy: "FOLLOWERS", dmRequests: true }),
    profile("p14", { typingIndicators: false }),
    profile("p16", { readReceipts: false }),
  ]);
  return {};
}

/** Puts back every chat of these members, what is said in it and what was told of it. */
async function reset(world: World) {
  const { db, ids } = world;
  const { member } = ids;
  const users = pals(world);
  await db.query(
    `delete from chat where id in (select "chatId" from chat_member where "userId" = any($1))`,
    [users],
  );
  await db.query(`delete from notification where "userId" = any($1)`, [users]);
  await db.query(`delete from conversation_pref where "userId" = any($1)`, [
    users,
  ]);
  await db.query(`update "user" set "requireAltText" = false where id = $1`, [
    member,
  ]);
  await put(db, "user_block", [
    { id: at(world, "block"), blockerId: member, blockedId: at(world, "p5") },
  ]);

  const chat = async (pal: string, more: Record<string, unknown> = {}) => {
    const [one, two] = [member, at(world, pal)].sort();
    const id = at(world, `c-${pal}`);
    await put(db, "chat", [
      {
        id,
        kind: "dm",
        dmKey: `${one}:${two}`,
        lastMessageAt: ago(1, "day"),
        ...more,
      },
    ]);
    await put(db, "chat_member", [
      { id: `${id}-1`, chatId: id, userId: one, slot: 1 },
      { id: `${id}-2`, chatId: id, userId: two, slot: 2 },
    ]);
  };
  const says = (
    pal: string,
    n: number,
    who: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, `m-${pal}-${n}`),
    chatId: at(world, `c-${pal}`),
    senderId: who,
    content: `said ${n}`,
    createdAt: ago(100 - n, "minute"),
    ...more,
  });
  const request = (
    pal: string,
    sender: string,
    recipient: string,
    status: string,
  ) => ({
    id: at(world, `rq-${pal}`),
    chatId: at(world, `c-${pal}`),
    senderId: sender,
    recipientId: recipient,
    status,
    createdAt: ago(1, "day"),
    ...(status === "pending" || status === "draft"
      ? {}
      : { decidedAt: ago(1, "day") }),
  });

  await chat("p6");
  await chat("p7");
  await chat("p8");
  await chat("p9");
  await chat("p10", { disappearAfterSec: 3600 });
  await chat("p11");
  await chat("p13");
  await chat("p14");
  await chat("p15");
  await chat("p16");
  await put(db, "message_request", [
    request("p7", member, at(world, "p7"), "pending"),
    request("p8", at(world, "p8"), member, "pending"),
    request("p9", member, at(world, "p9"), "draft"),
    request("p13", member, at(world, "p13"), "declined"),
    request("p11", at(world, "p11"), member, "accepted"),
  ]);
  await put(db, "chat_message", [
    says("p6", 1, at(world, "p6")),
    says("p6", 2, at(world, "p6"), { expiresAt: new Date(0) }),
    says("p6", 3, member),
    says("p7", 1, member, { read: true }),
    says("p8", 1, at(world, "p8"), { read: true }),
    says("p8", 2, at(world, "p8"), { read: true, deletedAt: ago(1, "hour") }),
    says("p15", 1, at(world, "p15")),
    says("p16", 1, at(world, "p16")),
  ]);
  await put(db, "conversation_pref", [
    {
      userId: at(world, "p15"),
      scopeKey: `dm:${at(world, "c-p15")}`,
      hideTyping: true,
      updatedAt: new Date(),
    },
  ]);
  // A conversation that `member` has no part in.
  const theirs = at(world, "theirs");
  const [one, two] = [at(world, "p1"), at(world, "p12")].sort();
  await put(db, "chat", [
    {
      id: theirs,
      kind: "dm",
      dmKey: `${one}:${two}`,
      lastMessageAt: ago(1, "day"),
    },
  ]);
  await put(db, "chat_member", [
    { id: `${theirs}-1`, chatId: theirs, userId: one, slot: 1 },
    { id: `${theirs}-2`, chatId: theirs, userId: two, slot: 2 },
  ]);
}

const rows = (world: World) => {
  const values = [pals(world)];
  const mine = `c.id in (select "chatId" from chat_member where "userId" = any($1))`;
  return [
    {
      text: `select c."dmKey", c.kind, c."lastMessageAt", cm."userId", cm.slot, cm.role
        from chat c join chat_member cm on cm."chatId" = c.id where ${mine} order by c."dmKey", cm.slot`,
      values,
    },
    {
      text: `select c."dmKey", m."senderId", m.content, m."gifUrl", m."gifAlt", m."imageUrls", m."imageAlts", m.read,
          m.kind, m."attachFlags", m."expiresAt" is null as kept, m."createdAt"
        from chat_message m join chat c on c.id = m."chatId" where ${mine} order by c."dmKey", m."createdAt", m.content`,
      values,
    },
    {
      text: `select c."dmKey", r."senderId", r."recipientId", r.status, r."createdAt", r."decidedAt"
        from message_request r join chat c on c.id = r."chatId" where ${mine} order by c."dmKey"`,
      values,
    },
    {
      text: `select "userId", "actorId", type, "entityType", "entityId", preview, "previewKey", "previewParams", link,
          read from notification where "userId" = any($1) order by "userId", "entityId"`,
      values,
    },
  ];
};

const to = (world: World, pal: string, more: Record<string, unknown> = {}) => ({
  recipientId: at(world, pal),
  content: 'Hello "there" 👋 https://example.com/x',
  ...more,
});

const START = "POST /api/messages";
const chatPaths = (world: World, action: string) =>
  ["p6", "p7", "p8", "p9", "p11", "p13", "p14", "p15", "p16"]
    .map((pal) => at(world, `c-${pal}`))
    .concat(at(world, "theirs"), at(world, "none"))
    .map((chat) => `/api/messages/${chat}/${action}`);

export const messagesWired: Domain = {
  name: "messages_wired",
  seed,
  cases: [
    // Who may be written to, one pal for each answer of the gate.
    {
      endpoint: START,
      paths: ["/api/messages"],
      before: reset,
      rows,
      readers: ["member", "nobody", "banned"],
      bodies: (world) =>
        [
          "p1",
          "p2",
          "p3",
          "p4",
          "p5",
          "p6",
          "p7",
          "p8",
          "p9",
          "p10",
          "p11",
          "p13",
          "none",
        ].map((pal) => to(world, pal)),
    },
    // Without words: a chat alone, or the draft of a request.
    {
      endpoint: START,
      paths: ["/api/messages"],
      before: reset,
      rows,
      readers: ["member"],
      bodies: (world) =>
        ["p1", "p2", "p3", "p6", "p7", "p9", "p13"].flatMap((pal) => [
          { recipientId: at(world, pal) },
          { recipientId: at(world, pal), content: "" },
        ]),
    },
    // What is sent, and every way for it to be wrong.
    {
      endpoint: START,
      paths: ["/api/messages"],
      before: reset,
      rows,
      bodies: (world) => {
        const own = `/api/feed/image/${world.ids.member}-1.webp`;
        const gif = " https://media.giphy.com/a\n.gif ";
        return [
          "",
          "{",
          "null",
          "[]",
          {},
          { recipientId: "" },
          { recipientId: 5 },
          { recipientId: world.ids.member, content: "me" },
          to(world, "p1", { content: null }),
          to(world, "p1", { content: "x".repeat(2001) }),
          to(world, "p1", { content: "😀".repeat(2000) }),
          to(world, "p1", { gifUrl: "nope" }),
          to(world, "p1", { gifUrl: "https://example.com/a" }),
          to(world, "p1", { gifUrl: gif, gifAlt: " a\n\u0007 wave " }),
          to(world, "p1", { gifAlt: "no gif" }),
          to(world, "p1", { gifAlt: "x".repeat(1001) }),
          to(world, "p1", { imageUrls: [own], imageAlts: [" one "] }),
          to(world, "p1", { imageUrls: [own], imageAlts: ["a", "b"] }),
          to(world, "p1", { imageUrls: ["/api/feed/image/another-1.webp"] }),
          to(world, "p1", { imageUrls: ["https://elsewhere.test/a.png"] }),
          to(world, "p1", { imageUrls: [own, own, own, own, 5] }),
          to(world, "p10", { imageUrls: [own] }),
          to(world, "p2", { gifUrl: gif }),
          to(world, "p2", { content: "  " }),
        ];
      },
    },
    // The sender who asks for descriptions of their own images.
    {
      endpoint: START,
      paths: ["/api/messages"],
      readers: ["member"],
      before: async (world) => {
        await reset(world);
        await world.db.query(
          `update "user" set "requireAltText" = true where id = $1`,
          [world.ids.member],
        );
      },
      rows,
      bodies: (world) => {
        const own = `/api/feed/image/${world.ids.member}-1.webp`;
        return [
          to(world, "p1", { imageUrls: [own] }),
          to(world, "p1", { imageUrls: [own], imageAlts: ["  "] }),
          to(world, "p1", { imageUrls: [own], imageAlts: ["a cat"] }),
        ];
      },
    },
    {
      endpoint: "POST /api/messages/$conversationId/typing",
      paths: (world) => chatPaths(world, "typing"),
      before: reset,
      rows,
      bodies: [
        { isTyping: true },
        { isTyping: false },
        { isTyping: "yes" },
        {},
        "",
        "{",
      ],
    },
    {
      endpoint: "POST /api/messages/$conversationId/read",
      paths: (world) => chatPaths(world, "read"),
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/messages/read-all",
      paths: ["/api/messages/read-all"],
      before: reset,
      rows,
    },
    {
      endpoint: "POST /api/messages/requests/$id",
      paths: (world) =>
        ["p8", "p7", "p11", "p9", "none"].map(
          (pal) => `/api/messages/requests/${at(world, `rq-${pal}`)}`,
        ),
      before: reset,
      rows,
      bodies: [
        { action: "accept" },
        { action: "decline" },
        { action: "other" },
        {},
        "",
        "{",
      ],
    },
  ],
};
