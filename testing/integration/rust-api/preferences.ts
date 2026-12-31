import type { Case, Domain } from "./cases";
import { put } from "./put";

/** Puts the member's and the other's preferences back. The admin has no row, so the first save makes one. */
const reset =
  (table: string): Case["before"] =>
  async ({ db, ids }) => {
    await db.query(`delete from ${table} where "userId" = any($1)`, [
      [ids.admin, ids.banned],
    ]);
  };
const rows =
  (table: string, columns: string): Case["rows"] =>
  ({ ids }) => [
    {
      text: `select "userId", ${columns} from ${table} where "userId" = any($1) order by 1, 2`,
      values: [Object.values(ids)],
    },
  ];

const write = (
  endpoint: string,
  table: string,
  columns: string,
  bodies: Case["bodies"],
): Case => ({
  endpoint,
  paths: [endpoint.split(" ")[1]!],
  bodies,
  before: reset(table),
  rows: rows(table, columns),
});

const keys = (overrides: unknown, singleKeys: unknown = "on") => ({
  singleKeys,
  overrides,
});

const writes: Case[] = [
  write(
    "PUT /api/preferences/keyboard",
    "keyboard_preference",
    '"singleKeys", overrides, "updatedAt"',
    [
      keys({}),
      keys({ "site.search": ["mod+k"] }),
      keys({ "site.palette": ["mod+p"] }, "alt"),
      keys({ "site.palette": ["a", "b"] }),
      keys({ "site.compose": ["mod+W"] }),
      keys({ "site.compose": ["g"] }),
      keys({ "site.compose": ["/"] }),
      keys({ "site.compose": ["N"] }, "off"),
      keys({ gone: ["a"] }),
      keys({ "site.compose": [] }),
      keys({ "site.compose": "n" }),
      keys({ ["x".repeat(65)]: ["a"] }),
      keys({}, "maybe"),
      { singleKeys: "on" },
      {},
    ],
  ),
  write(
    "PUT /api/preferences/email",
    "notification_preference",
    '"emailSecurity", "emailAnnouncements", "emailProduct", "emailDigest"',
    [
      {},
      { digest: true },
      { security: false, product: true },
      { x: 1 },
      { digest: 1 },
    ],
  ),
  write(
    "PUT /api/preferences/notifications",
    "notification_preference",
    'matrix, "quietStart", "quietEnd", tz, likes, reposts, comments, mentions, follows, system',
    [
      {},
      { matrix: {} },
      {
        matrix: { social: { inapp: false, more: 1 }, messages: { push: true } },
      },
      { quietStart: 0, quietEnd: 1439, tz: "Europe/Lisbon" },
      { quietStart: null, quietEnd: null, tz: null },
      { quietStart: 1440 },
      { tz: "x".repeat(41) },
      { matrix: { other: {} } },
      { matrix: { social: null } },
      { matrix: null },
    ],
  ),
  {
    endpoint: "GET /api/notifications/preferences",
    paths: ["/api/notifications/preferences"],
  },
  write(
    "PUT /api/notifications/preferences",
    "notification_preference",
    "likes, comments, follows, mentions, reposts, system, matrix",
    [
      {},
      { likes: false },
      { likes: true, system: false, more: 1 },
      { likes: null },
      [],
    ],
  ),
  {
    endpoint: "GET /api/preferences/appearance",
    paths: ["/api/preferences/appearance"],
  },
  write(
    "PUT /api/preferences/appearance",
    "appearance_preference",
    'style, accent, "customAccent", "fontScale", density, "readableFont", "colorVision", "jellyMotion", "fontMain", "fontReading", "fontMono", "updatedAt"',
    [
      {},
      {
        style: "graphite",
        fontScale: 1125,
        density: "compact",
        readableFont: true,
      },
      { style: null, colorVision: "none", jellyMotion: "still", flyover: "on" },
      {
        colorVision: "protanopia",
        fontMain: "inter",
        fontReading: "same",
        fontMono: "dm-mono",
      },
      { fontMain: null, fontReading: null },
      { style: "steel" },
      { fontScale: 900 },
      { fontMain: "same" },
      { fontMono: "inter" },
      { readableFont: null },
      null,
    ],
  ),
  {
    endpoint: "GET /api/preferences/layout",
    paths: ["/api/preferences/layout"],
  },
  write(
    "PUT /api/preferences/layout",
    "layout_preference",
    'sidebar, "homeStack", "toolPins", "updatedAt"',
    [
      {},
      {
        sidebar: {
          pinned: ["/tools", "/games"],
          hidden: ["/games", "/news", "/news"],
          order: ["/news", "/"],
          segments: [
            { id: "a", name: "  Mine\n\t too ", items: ["/news", "/news"] },
            { id: "a", name: "", items: ["/news", "/games"], more: 1 },
          ],
          more: 1,
        },
      },
      {
        homeStack: [
          { kind: "wallet", collapsed: true },
          { kind: "wallet" },
          { kind: "arcade", collapsed: false },
        ],
        toolPins: ["image", "compress", "gone"],
      },
      { sidebar: {}, homeStack: [], toolPins: [] },
      { sidebar: null },
      { sidebar: { hidden: ["/"] } },
      { homeStack: [{ kind: "x" }] },
      { toolPins: ["A"] },
    ],
  ),
  {
    endpoint: "GET /api/preferences/muted-words",
    paths: ["/api/preferences/muted-words"],
  },
  {
    ...write(
      "PUT /api/preferences/muted-words",
      "user_profile",
      '"mutedWords", (select array_agg(key order by key) from jsonb_object_keys("mutedWordExpiries") key)',
      () => {
        const soon = Date.now() + 86_400_000;
        return [
          { words: [] },
          {
            words: [
              "  Ünï ",
              "ünï",
              "",
              "b",
              "10",
              "2",
              "constructor",
              "x".repeat(60),
            ],
          },
          { words: ["a", "b", "2"], expiries: { " A ": soon, b: 1, 2: soon } },
          { words: [`${"x".repeat(49)}\u{1f600}`] },
          { words: Array.from({ length: 120 }, (_, n) => `w${n}`) },
          { words: Array.from({ length: 401 }, () => "a") },
          { words: ["a"], expiries: { a: "soon" } },
          { words: ["a"], expiries: [] },
          {},
        ];
      },
    ),
    // Rows of this table are other domains' too.
    before: undefined,
  },
  {
    endpoint: "GET /api/preferences/presence",
    paths: ["/api/preferences/presence"],
  },
  {
    ...write(
      "PUT /api/preferences/presence",
      "user_profile",
      '"presenceVisibility", "presenceDetail"',
      [
        {},
        { presenceVisibility: "nobody" },
        { presenceDetail: false },
        { presenceVisibility: "all" },
      ],
    ),
    before: undefined,
  },
  {
    endpoint: "PUT /api/preferences/conversation",
    paths: ["/api/preferences/conversation"],
    bodies: ({ ids }) => [
      { scopeKey: "post:abc" },
      {
        scopeKey: "post:abc",
        muteUntil: "2001-02-03T04:05:06.789Z",
        mentionsOnly: true,
      },
      { scopeKey: "post:abc", muteUntil: null },
      { scopeKey: "post:abc", pinned: false },
      { scopeKey: "post:abc", pinned: true },
      { scopeKey: `dm:${ids.member}-chat`, pinned: true },
      { scopeKey: `dm:${ids.member}-chat`, pinned: true, mentionsOnly: true },
      { scopeKey: `dm:${ids.member}-chat`, pinned: false },
      { scopeKey: `dm:${ids.member}-full`, pinned: true },
      { scopeKey: "post:abc", muteUntil: "2001-02-03T04:05Z" },
      { scopeKey: "post:abc", muteUntil: "2001-02-30T04:05:06Z" },
      { scopeKey: "other:abc" },
      { scopeKey: `post:${"x".repeat(61)}` },
      {},
    ],
    async before({ db, ids }) {
      await db.query('delete from conversation_pref where "scopeKey" like $1', [
        "post:abc",
      ]);
      await db.query('delete from conversation_pref where "scopeKey" like $1', [
        `dm:${ids.member}-%`,
      ]);
      // Five pins on chats they are in, and two chats more: the sixth is refused.
      for (const name of ["chat", "full", "p0", "p1", "p2", "p3", "p4"]) {
        const chat = `${ids.member}-${name}`;
        await db.query(
          `insert into chat (id, kind) values ($1, 'dm') on conflict do nothing`,
          [chat],
        );
        await db.query(
          `insert into chat_member (id, "chatId", "userId", slot) values ($1, $1, $2, 0) on conflict do nothing`,
          [chat, ids.member],
        );
        if (name.startsWith("p"))
          await db.query(
            `insert into conversation_pref ("userId", "scopeKey", pinned, "updatedAt") values ($1, $2, true, now())`,
            [ids.member, `dm:${chat}`],
          );
      }
      // Without the last pin there is room for one.
      await db.query(
        'delete from conversation_pref where "userId" = $1 and "scopeKey" = $2',
        [ids.member, `dm:${ids.member}-p4`],
      );
    },
    rows: ({ ids }) => [
      {
        text: `select "userId", "scopeKey", "muteUntil", "mentionsOnly", pinned from conversation_pref where "userId" = any($1) and ("scopeKey" = 'post:abc' or "scopeKey" like 'dm:%') order by 1, 2`,
        values: [Object.values(ids)],
      },
    ],
  },
];

export const preferences: Domain = {
  name: "preferences",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const updatedAt = new Date();
    await put(world, "keyboard_preference", [
      {
        userId: member,
        singleKeys: "alt",
        updatedAt,
        overrides: {
          "site.search": ["mod+k"],
          "site.go.home": ["x", "+"],
          "site.compose": ["mod+W"],
          "site.help": ["a", "b", "c"],
          "site.explore": ["👍"],
          "site.palette": "k",
          "feed.nav.like": [],
          "feed.nav.open": ["shift+enter", "mod++"],
          "feed.nav.save": ["ctrl"],
          "feed.nav.next": ["K", 5],
          "feed.nav.prev": ["K"],
          gone: ["a"],
          1: ["a"],
        },
      },
      { userId: other, singleKeys: "maybe", overrides: "[]", updatedAt },
      { userId: admin, singleKeys: "off", overrides: "null", updatedAt },
    ]);
    await put(world, "notification_preference", [
      {
        userId: member,
        likes: false,
        reposts: true,
        mentions: false,
        emailSecurity: false,
        emailProduct: true,
        quietStart: 1320,
        quietEnd: 0,
        tz: "Europe/Lisbon",
        matrix: {
          system: { email: false },
          social: { push: false, inapp: true, email: true },
          events: { inapp: false },
        },
      },
      {
        userId: other,
        follows: false,
        system: false,
        emailAnnouncements: false,
        emailDigest: true,
        matrix: { follows: { inapp: true } },
      },
      { userId: admin, matrix: { social: { inapp: false } } },
      { userId: banned, comments: false, matrix: "null" },
    ]);
    await put(world, "game_assist_preference", [
      { userId: member, holdToPress: true, speedFloorPerMille: 725, updatedAt },
      { userId: other, colorSafe: true, speedFloorPerMille: 100, updatedAt },
      {
        userId: admin,
        calmVisuals: true,
        noTimedInput: true,
        speedFloorPerMille: 5000,
        updatedAt,
      },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/preferences/keyboard",
      paths: ["/api/preferences/keyboard"],
    },
    {
      endpoint: "GET /api/preferences/email",
      paths: ["/api/preferences/email"],
    },
    {
      endpoint: "GET /api/preferences/notifications",
      paths: ["/api/preferences/notifications"],
    },
    {
      endpoint: "GET /api/settings/game-assists",
      paths: ["/api/settings/game-assists"],
    },

    ...writes,
  ],
};
