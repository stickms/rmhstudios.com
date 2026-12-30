import type { Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string) => `${ids.member}-m-${name}`;

/** The chat of `member` with the person of this number. */
const dm = (world: World, n: number) => id(world, `d${n}`);

/**
 * Conversations of `member` with thirty people, each of another kind, one of two others, and what is said in them. The
 * comments say what `member` may see.
 */
async function conversations(world: World) {
  const { db, ids } = world;
  const { member, other, admin } = ids;
  const at = (name: string) => id(world, name);
  const person = (n: number) => at(`u${n}`);
  const all = Array.from({ length: 34 }, (_, n) => n);
  await people(
    db,
    all.map((n) => ({
      id: person(n),
      name: n === 14 ? null : `Pal ${n} "Ö"`,
      username: `${at("pal")}_${n}`,
      handle: n % 2 ? `${at("h").toLowerCase()}${n}` : null,
      image: n % 3 ? null : "/pal.png",
      isBot: n === 10,
    })),
  );
  const profile = (n: number, more: Record<string, unknown>) => ({
    id: person(n),
    userId: person(n),
    updatedAt: new Date(),
    ...more,
  });
  await put(db, "user_profile", [
    profile(1, { readReceipts: false }),
    profile(3, { dmPrivacy: "NONE", dmRequests: true }),
    profile(4, { dmPrivacy: "NONE", dmRequests: true }),
    profile(9, {
      dmPrivacy: "NONE",
      dmRequests: true,
      displayName: 'Shown "9"',
      customImage: "/own.png",
    }),
    profile(21, { dmPrivacy: "FOLLOWERS", dmRequests: true }),
    profile(22, { dmPrivacy: "NONE", dmRequests: true }),
    profile(23, { dmPrivacy: "FOLLOWERS", dmRequests: true }),
    profile(24, { dmPrivacy: "NONE", dmRequests: true }),
    profile(25, { dmPrivacy: "NONE", dmRequests: false }),
    profile(33, { dmPrivacy: "NONE", dmRequests: true }),
  ]);
  await put(db, "follow", [
    { id: at("dmf"), followerId: person(23), followingId: member },
  ]);

  const chat = async (
    name: string,
    one: string,
    two: string,
    minutes: number,
    more: Record<string, unknown> = {},
  ) => {
    await put(db, "chat", [
      {
        id: at(name),
        kind: "dm",
        dmKey: `${one}:${two}`,
        lastMessageAt: ago(minutes, "minute"),
        ...more,
      },
    ]);
    await put(db, "chat_member", [
      { id: `${at(name)}-2`, chatId: at(name), userId: two, slot: 2 },
      { id: `${at(name)}-1`, chatId: at(name), userId: one, slot: 1 },
    ]);
  };
  for (const n of all.slice(0, 33))
    await chat(
      `d${n}`,
      // In some they come first, in some second.
      n % 4 === 3 ? person(n) : member,
      n % 4 === 3 ? member : person(n),
      // What `member` may not see is the newest. Several are of one moment, which their ids then order.
      [5, 6, 8].includes(n) ? n : n < 24 ? 100 + n : 200,
      n ? {} : { disappearAfterSec: 3600, themeKey: "ocean" },
    );
  // One that `member` has no part in, and one of who has asked too much today.
  await chat("theirs", other, admin, 1);
  await chat("capped", other, person(33), 1);

  const request = (
    n: number,
    sender: string,
    recipient: string,
    status: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(`rq${n}`),
    chatId: dm(world, n),
    senderId: sender,
    recipientId: recipient,
    status,
    ...more,
  });
  await put(db, "message_request", [
    // Sent, and so never "read".
    request(3, member, person(3), "pending"),
    request(4, member, person(4), "declined", { decidedAt: ago(1, "day") }),
    // Waiting for `member`, who sees it in the Requests folder alone.
    request(5, person(5), member, "pending", { createdAt: ago(1, "minute") }),
    // Declined by `member`, who has written nothing there, and who has.
    request(6, person(6), member, "declined", { decidedAt: ago(1, "day") }),
    request(7, person(7), member, "declined", { decidedAt: ago(1, "day") }),
    request(8, person(8), member, "draft"),
    request(9, member, person(9), "draft"),
    request(10, person(10), member, "accepted", { decidedAt: ago(1, "day") }),
    // Declined so long ago that `member` may ask again.
    request(24, member, person(24), "declined", { decidedAt: ago(31, "day") }),
  ]);
  await put(db, "user_block", [
    { id: at("b19"), blockerId: member, blockedId: person(19) },
    { id: at("b20"), blockerId: person(20), blockedId: member },
  ]);

  const says = (
    name: string,
    n: number,
    who: string,
    minutes: number,
    content: string,
    more = {},
  ) => ({
    id: at(name),
    chatId: dm(world, n),
    senderId: who,
    content,
    createdAt: ago(minutes, "minute"),
    ...more,
  });
  const media = {
    imageUrls: ["/x.png", "/y.png"],
    imageAlts: [" one "],
    gifUrl: "https://g.if/1",
    gifAlt: "moves",
  };
  const question = { question: 'Which "one"?', options: ["a", "b", "c"] };
  await put(db, "chat_message", [
    says("a01", 0, member, 60, "zebra first \u2028 <b>", media),
    says("a02", 0, person(0), 59, "zebra answer", {
      read: true,
      editedAt: ago(58, "minute"),
      forwardCount: 2,
    }),
    says("a03", 0, member, 58, "zebra secret taken back", {
      ...media,
      deletedAt: ago(57, "minute"),
      audioUrl: "/v.ogg",
      audioDurationMs: 5,
      audioPeaks: [0.5],
      meta: { secret: 1 },
    }),
    says("a04", 0, person(0), 57, "zebra removed", {
      deletedAt: ago(1),
      deletedBy: "moderator",
    }),
    says("a05", 0, member, 56, "zebra burnt", { expiresAt: ago(1, "minute") }),
    says("a06", 0, member, 55, "zebra not yet burnt", {
      expiresAt: new Date("2099-01-01"),
    }),
    says("a07", 0, person(0), 54, "zebra hidden by member"),
    says("a08", 0, member, 53, "📊", { kind: "poll", meta: question }),
    says("a09", 0, member, 52, "📊", {
      kind: "poll",
      meta: question,
      deletedAt: ago(1),
    }),
    says("a10", 0, person(0), 51, "", {
      audioUrl: "/v.ogg",
      audioDurationMs: 1234,
      audioPeaks: [0, 0.25, 1, 0.1 + 0.2],
      kind: "voice",
      meta: { 2: "b", 1: "a", x: null },
    }),
    says("a11", 0, member, 50, "zebra last", { read: true }),
    ...[1, 2, 3, 4].map((n) =>
      says(`b${n}`, n, member, 50, "zebra asks", { read: true }),
    ),
    says("b5", 5, person(5), 50, "zebra waits for an answer", { read: true }),
    says("b6", 6, person(6), 50, "zebra was declined", { read: true }),
    says("b7", 7, person(7), 50, "zebra was declined"),
    says("b7b", 7, member, 49, "and answered"),
    says("b8", 8, person(8), 50, "zebra draft"),
    says("b10", 10, person(10), 50, "zebra accepted"),
    says("b11", 11, person(11), 50, "zebra taken back", {
      ...media,
      deletedAt: new Date(),
      deletedBy: "sender",
    }),
    says("b12", 12, person(12), 50, "zebra burnt", { expiresAt: new Date(0) }),
    says("b12a", 12, person(12), 51, " zebra spoke ", { audioUrl: "/v.ogg" }),
    says("b13", 13, person(13), 50, " ", { imageUrls: ["/x.png"] }),
    says("b14", 14, person(14), 50, "", { gifUrl: "https://g.if/2" }),
    ...[1, 2, 3].map((i) =>
      says(`b16-${i}`, 16, person(16), 50 + i, `unread ${i}`),
    ),
    says("b16-4", 16, person(16), 60, "unread and gone", {
      deletedAt: new Date(),
    }),
    says("b16-5", 16, person(16), 61, "unread and burnt", {
      expiresAt: new Date(0),
    }),
    says("b16-6", 16, member, 62, "own"),
    says("b17", 17, person(17), 50, "only unread one, taken back", {
      deletedAt: new Date(),
    }),
    says("b18", 18, person(18), 50, "only unread one, burnt", {
      expiresAt: new Date(0),
    }),
    says("b19", 19, person(19), 50, "zebra by who is blocked"),
    says("b20", 20, person(20), 50, "zebra by who blocked"),
    says("b22", 22, member, 50, "they spoke before"),
    {
      ...says("c1", 0, other, 5, "zebra of the two others"),
      chatId: at("theirs"),
    },
    ...Array.from({ length: 60 }, (_, i) =>
      says(
        `long-${i}`,
        31,
        i % 3 ? member : person(31),
        1000 - (i >> 1),
        `n ${i}`,
      ),
    ),
  ]);
  await put(db, "direct_message_hide", [
    { messageId: at("a07"), userId: member },
    { messageId: at("a02"), userId: person(0) },
  ]);
  await put(
    db,
    "chat_message_reaction",
    (
      [
        ["a02", member, "🔥"],
        ["a02", person(0), "👍"],
        ["a03", person(0), "😮"],
      ] as const
    ).map(([on, userId, emoji], i) => ({
      id: at(`re${i}`),
      messageId: at(on),
      userId,
      emoji,
    })),
  );
  await put(
    db,
    "chat_poll_vote",
    (
      [
        ["a08", member, 1],
        ["a08", person(0), 1],
        ["a09", person(0), 7],
      ] as const
    ).map(([on, userId, optionIdx], i) => ({
      id: at(`vo${i}`),
      messageId: at(on),
      userId,
      optionIdx,
    })),
  );

  const pref = (userId: string, n: number, more: Record<string, unknown>) => ({
    userId,
    scopeKey: `dm:${dm(world, n)}`,
    updatedAt: new Date(),
    ...more,
  });
  await put(db, "conversation_pref", [
    pref(member, 2, { hideReceipts: true, hideTyping: true }),
    pref(member, 15, { pinned: true, muteUntil: new Date("2099-01-01") }),
    pref(member, 26, { pinned: true, mentionsOnly: true }),
    pref(member, 25, { pinned: true }),
    // Pins of what waits for them, and of what is not theirs.
    pref(member, 5, { pinned: true }),
    { ...pref(member, 0, { pinned: true }), scopeKey: `dm:${at("theirs")}` },
    pref(member, 12, { muteUntil: new Date(0) }),
    pref(person(13), 13, { pinned: true, mentionsOnly: true }),
  ]);
  await put(
    db,
    "chat_folder_item",
    [
      dm(world, 0),
      dm(world, 11),
      dm(world, 5),
      dm(world, 15),
      at("theirs"),
      "bad id",
    ].map((chat) => ({
      folderId: at("folder-chats"),
      scopeKey: `dm:${chat}`,
    })),
  );
  await put(
    db,
    "chat_pin",
    ["a01", "a03", "a05", "a06", "a10", "c1"].map((message, i) => ({
      id: at(`pin${i}`),
      scopeKey: `dm:${dm(world, 0)}`,
      messageId: at(message),
      pinnedById: i % 2 ? member : person(0),
      createdAt: ago(i >> 1, "minute"),
    })),
  );
}

/** Requests to `member`, messages for later, and who is away. */
async function waiting(world: World) {
  const { db, ids } = world;
  const { member, other, admin, banned } = ids;
  const at = (name: string) => id(world, name);
  const asker = (n: number) => at(`q${n}`);
  const all = Array.from({ length: 26 }, (_, n) => n);
  await people(
    db,
    all.map((n) => ({
      id: asker(n),
      name: `Asker ${n}`,
      username: n % 2 ? null : at(`asker${n}`),
    })),
  );
  await put(db, "user_profile", [
    {
      id: asker(2),
      userId: asker(2),
      displayName: "Shown",
      customImage: "/2.png",
      updatedAt: new Date(),
    },
  ]);
  const chat = (n: number) => at(`qc${n}`);
  await put(
    db,
    "chat",
    all.map((n) => ({
      id: chat(n),
      kind: "dm",
      dmKey: `${member}:${asker(n)}`,
    })),
  );
  await put(
    db,
    "message_request",
    all.map((n) => ({
      id: at(`qr${n}`),
      chatId: chat(n),
      senderId: asker(n),
      recipientId: member,
      status: n === 25 ? "declined" : "pending",
      createdAt: ago(n >> 1, "hour"),
    })),
  );
  await put(db, "user_block", [
    { id: at("qb1"), blockerId: member, blockedId: asker(3) },
    { id: at("qb2"), blockerId: asker(4), blockedId: member },
    { id: at("qb3"), blockerId: asker(5), blockedId: other },
  ]);
  await put(
    db,
    "chat_message",
    all
      .filter((n) => n !== 6)
      .flatMap((n) =>
        [0, 1].map((i) => ({
          id: at(`qm${n}-${i}`),
          chatId: chat(n),
          senderId: n === 7 && i ? member : asker(n),
          content: `Let me in ${n} ${i}`,
          createdAt: ago(10 - i, "minute"),
          deletedAt: n === 8 && i ? new Date() : null,
          expiresAt: n === 9 ? new Date(0) : null,
        })),
      ),
  );
  // Who has asked twenty times today may ask nobody else.
  await put(
    db,
    "chat",
    all.map((n) => ({
      id: at(`oc${n}`),
      kind: "dm",
      dmKey: `${other}:${asker(n)}`,
    })),
  );
  await put(
    db,
    "message_request",
    all.map((n) => ({
      id: at(`or${n}`),
      chatId: at(`oc${n}`),
      senderId: other,
      recipientId: asker(n),
      status: "declined",
    })),
  );

  const later = (n: number, more: Record<string, unknown> = {}) => ({
    id: at(`later${n}`),
    chatId: dm(world, n % 3),
    senderId: member,
    content: `Later "${n}"`,
    sendAt: new Date(Date.UTC(2030, 0, 1 + (n >> 1), 1, 2, 3, 45)),
    updatedAt: new Date(),
    ...more,
  });
  await put(db, "scheduled_chat_message", [
    later(0, {
      imageUrls: ["/a.png", "/b.png"],
      imageAlts: [" one "],
      gifUrl: "https://g.if",
      gifAlt: "moves",
    }),
    later(1, { gifAlt: "of nothing", status: "sending" }),
    later(2, { status: "failed", failCode: "blocked" }),
    later(3, {
      status: "failed",
      failCode: "nonsense",
      imageUrls: null,
      imageAlts: null,
    }),
    later(4, { senderId: other }),
  ]);

  const day = (n: number) => new Date(Date.now() + n * 86_400_000);
  const row = (
    who: string,
    name: string,
    tz: string,
    from: Date,
    to: Date,
  ) => ({
    id: at(`away-${name}`),
    userId: who,
    body: `Away "${name}"`,
    startsAt: from,
    endsAt: to,
    tz,
  });
  await put(db, "away_message", [
    // Just after midnight there, still the day before in UTC, and the other way round.
    {
      ...row(
        member,
        "member",
        "Asia/Tokyo",
        new Date("2026-06-30T15:00:00Z"),
        new Date("2099-07-01T15:00:00Z"),
      ),
      showOnProfile: true,
    },
    row(
      other,
      "other",
      "MET",
      new Date("2026-06-30T22:30:00Z"),
      new Date("2099-12-31T23:00:00Z"),
    ),
    row(admin, "admin", "-03:30", day(1), new Date("2099-01-02T03:30:00Z")),
    row(banned, "banned", "UTC", day(-3), day(-1)),
  ]);
  await put(
    db,
    "away_reply_sent",
    [2, 0, 1].map((n) => ({ awayId: at("away-member"), chatId: dm(world, n) })),
  );
}

export const messages: Domain = {
  name: "messages",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const at = (name: string) => id(world, name);

    // Saved Messages: of `member` with a note behind those that are gone, of `other` with a picture, of `admin` with
    // nothing left. `banned` has never opened it.
    const own = (who: string) => ({
      id: at(`own-${who}`),
      kind: "dm",
      dmKey: `${who}:${who}`,
    });
    await put(db, "chat", [own(member), own(other), own(admin)]);
    await put(db, "chat", [
      { id: at("own-group"), kind: "group", dmKey: `${banned}:${banned}` },
    ]);
    await put(
      db,
      "chat_member",
      [member, other, admin].map((who) => ({
        id: at(`own-${who}-1`),
        chatId: at(`own-${who}`),
        userId: who,
        slot: 1,
      })),
    );
    const note = (
      name: string,
      who: string,
      minutes: number,
      content: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: at(name),
      chatId: at(`own-${who}`),
      senderId: who,
      content,
      createdAt: ago(minutes, "minute"),
      ...more,
    });
    await put(db, "chat_message", [
      note("n1", member, 9, '  remember "the" <milk> 👍 \u2028'),
      note("n2", member, 8, "taken back", { deletedAt: new Date() }),
      note("n3", member, 7, "burnt", { expiresAt: ago(1, "minute") }),
      note("n4", other, 3, " ", {
        imageUrls: ["/a.png"],
        expiresAt: new Date("2099-01-01"),
      }),
      note("n5", admin, 3, "burnt", { expiresAt: new Date(0) }),
    ]);

    await put(db, "chat_folder", [
      ...Array.from({ length: 11 }, (_, n) => ({
        id: at(`folder-${n}`),
        userId: member,
        name: `Folder ${n} é`,
        position: n >> 2,
        createdAt: ago((n >> 1) * 1000),
      })),
      { id: at("folder-other"), userId: other, name: "Not yours", position: 0 },
      { id: at("folder-chats"), userId: admin, name: "Chats", position: 0 },
    ]);
    await db.query('update chat_folder set "userId" = $1 where id = $2', [
      member,
      at("folder-chats"),
    ]);
    await put(db, "chat_folder_item", [
      ...["dm:b", "dm:A", "group:x", "dm:a-1"].map((scopeKey) => ({
        folderId: at("folder-2"),
        scopeKey,
      })),
      ...Array.from({ length: 203 }, (_, n) => ({
        folderId: at("folder-3"),
        scopeKey: `dm:${n}`,
      })),
      { folderId: at("folder-other"), scopeKey: "dm:theirs" },
    ]);

    const pref = (scopeKey: string, more: Record<string, unknown>) => ({
      userId: member,
      scopeKey,
      updatedAt: new Date(),
      ...more,
    });
    await put(db, "conversation_pref", [
      pref("dm:muted", {
        muteUntil: new Date("2099-01-01"),
        mentionsOnly: true,
        pinned: true,
      }),
      pref("dm:over", { muteUntil: new Date(0) }),
      pref("group:over", { muteUntil: new Date(0), mentionsOnly: true }),
      { ...pref("post:x_-9", { pinned: true }), userId: other },
    ]);

    await conversations(world);
    await waiting(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/chat-folders", paths: ["/api/chat-folders"] },
    { endpoint: "GET /api/messages/saved", paths: ["/api/messages/saved"] },
    {
      endpoint: "GET /api/preferences/conversation",
      paths: [
        ...[
          "dm:muted",
          "dm:over",
          "group:over",
          "post:x_-9",
          "space:nothing",
          "game-thread:nothing",
          `dm:${"x".repeat(60)}`,
          `dm:${"x".repeat(61)}`,
          "dm:",
          "dm:a:b",
          "mail:a",
          "dm:a%0A",
          "dm:%C3%A9",
          "%20dm:a",
          "",
        ].map((key) => `/api/preferences/conversation?scopeKey=${key}`),
        "/api/preferences/conversation",
      ],
    },
    { endpoint: "GET /api/messages/away", paths: ["/api/messages/away"] },
    {
      endpoint: "GET /api/messages/requests",
      paths: (world) => [
        "/api/messages/requests",
        ...["qr19", "qr20", "qr3", "qr25", "or3", "none"].map(
          (name) => `/api/messages/requests?cursor=${id(world, name)}`,
        ),
        "/api/messages/requests?cursor=",
        `/api/messages/requests?cursor=${"x".repeat(65)}`,
      ],
    },
    { endpoint: "GET /api/messages/sidebar", paths: ["/api/messages/sidebar"] },
    {
      endpoint: "GET /api/messages/scheduled",
      paths: (world) => [
        "/api/messages/scheduled",
        `/api/messages/scheduled?chatId=${dm(world, 0)}`,
        `/api/messages/scheduled?chatId=${dm(world, 1)}`,
        "/api/messages/scheduled?chatId=none",
        "/api/messages/scheduled?chatId=",
        `/api/messages/scheduled?chatId=${"x".repeat(65)}`,
      ],
    },
    {
      endpoint: "GET /api/messages",
      paths: (world) => [
        "/api/messages",
        ...[
          dm(world, 0),
          dm(world, 14),
          dm(world, 15),
          dm(world, 27),
          dm(world, 5),
          id(world, "theirs"),
          "none",
        ].map((cursor) => `/api/messages?cursor=${cursor}`),
        "/api/messages?filter=unread",
        "/api/messages?filter=read",
        "/api/messages?cursor=&folder=&filter=",
        ...[
          "folder-chats",
          "folder-other",
          "folder-5",
          "folder-3",
          "none",
        ].flatMap((folder) => [
          `/api/messages?folder=${id(world, folder)}`,
          `/api/messages?folder=${id(world, folder)}&filter=unread`,
        ]),
        `/api/messages?folder=${id(world, "folder-chats")}&cursor=${dm(world, 0)}`,
      ],
    },
    {
      endpoint: "GET /api/messages/search",
      paths: [
        "zebra",
        "ZEBRA%20",
        "zebra%20secret",
        "zebra%20burnt",
        "zebra%20waits",
        "zebra%20of%20the%20two",
        "zebra%20hidden",
        "answered",
        "pal%2010",
        "pal%205%20",
        "shown",
        "integ%20rust",
        "remember",
        "z_bra",
        "%25",
        "%5C",
        "%22",
        "nothing-of-the-kind",
        "",
        "%20",
      ]
        .map((q) => `/api/messages/search?q=${q}`)
        .concat("/api/messages/search"),
    },
    {
      endpoint: "GET /api/messages/$conversationId/thread",
      paths: (world) => {
        const of = (chat: string, query = "") =>
          `/api/messages/${chat}/thread${query}`;
        const own = id(world, `own-${world.ids.member}`);
        return [
          of(dm(world, 0)),
          of(dm(world, 0), "?limit=3"),
          of(dm(world, 0), `?limit=3&cursor=${id(world, "a08")}`),
          of(dm(world, 0), `?cursor=${id(world, "a07")}`),
          // Of another conversation, and of one whose time is up.
          of(dm(world, 0), `?cursor=${id(world, "c1")}`),
          of(dm(world, 0), `?cursor=${id(world, "a05")}`),
          of(dm(world, 0), "?cursor=none"),
          ...Array.from({ length: 33 }, (_, n) => of(dm(world, n))),
          of(dm(world, 3), `?cursor=${id(world, "b3")}`),
          ...[1, 7, 59, 60, 100].map((limit) =>
            of(dm(world, 31), `?limit=${limit}`),
          ),
          of(dm(world, 31), `?limit=20&cursor=${id(world, "long-30")}`),
          of(dm(world, 31), `?limit=20&cursor=${id(world, "long-31")}`),
          of(id(world, "theirs")),
          of(id(world, "capped")),
          of(own),
          of(id(world, `own-${world.ids.other}`)),
          of(id(world, "group")),
          of("none"),
          ...[
            "?limit=0",
            "?limit=101",
            "?limit=",
            "?limit=1.5",
            "?limit=%202%20",
            "?limit=0x3",
            "?cursor=",
            "?limit=x",
          ].map((query) => of(dm(world, 0), query)),
          of(dm(world, 0), `?cursor=${"x".repeat(65)}`),
        ];
      },
    },
    {
      endpoint: "GET /api/chats/$kind/$id/meta",
      paths: (world) => [
        ...[0, 1, 2, 4, 5, 6, 8].map(
          (n) => `/api/chats/dm/${dm(world, n)}/meta`,
        ),
        `/api/chats/dm/${id(world, `own-${world.ids.member}`)}/meta`,
        `/api/chats/dm/${id(world, "theirs")}/meta`,
        `/api/chats/dm/${id(world, "group")}/meta`,
        `/api/chats/group/${id(world, "group")}/meta`,
        `/api/chats/group/${id(world, "their-group")}/meta`,
        `/api/chats/group/${dm(world, 0)}/meta`,
        `/api/chats/space/${dm(world, 0)}/meta`,
        "/api/chats/dm/none/meta",
      ],
    },
  ],
};
