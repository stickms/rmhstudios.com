import type { Case, Domain, World } from "./cases";
import { put } from "./put";

/** Writes are asked by these three, whose rows are put back: one has a row, one other, one none. */
const WRITERS = ["member", "other", "banned", "nobody"] as const;

async function reset({ db, ids }: World) {
  const all = [ids.member, ids.other, ids.banned];
  for (const table of ["notification_preference", "game_assist_preference"])
    await db.query(`delete from ${table} where "userId" = any($1)`, [all]);
  await db.query(
    `insert into notification_preference ("userId", likes, mentions, "emailProduct", "quietStart", tz, matrix)
     values ($1, false, false, true, 30, 'Europe/Lisbon', '{"social":{"push":false},"events":{"inapp":false}}')`,
    [ids.member],
  );
  await db.query(
    `insert into game_assist_preference ("userId", "holdToPress", "speedFloorPerMille", "updatedAt")
     values ($1, true, 725, '2020-01-01')`,
    [ids.member],
  );
  await db.query(
    `delete from conversation_pref where "userId" = any($1) and "scopeKey" = any($2)`,
    [all, scopes(ids.member)],
  );
  await db.query(
    `insert into conversation_pref ("userId", "scopeKey", "muteUntil", "mentionsOnly", "updatedAt")
     values ($1, 'group:one', '2099-01-01', false, '2020-01-01'), ($1, 'post:two', '2020-01-01', true, '2020-01-01')`,
    [ids.member],
  );
  // Five pinned, the limit, and one that is gone.
  await db.query(
    `insert into conversation_pref ("userId", "scopeKey", pinned, "updatedAt")
     select $1, key, true, '2020-01-01' from unnest($2::text[]) as key`,
    [
      ids.member,
      [0, 1, 2, 3, 4].map((n) => `dm:${ids.member}-pc-${n}`).concat("dm:gone"),
    ],
  );
  await db.query(
    `update user_profile set "presenceVisibility" = 'mutuals', "presenceDetail" = true, "mutedWords" = '{old}',
     "mutedWordExpiries" = '{}', "updatedAt" = '2020-01-01' where "userId" = any($1)`,
    [all],
  );
}

const scopes = (member: string) => [
  "group:one",
  "post:two",
  "space:new",
  "dm:gone",
  "dm:not-mine",
  ...[0, 1, 2, 3, 4, 5, 6].map((n) => `dm:${member}-pc-${n}`),
];

const CONVERSATIONS: Case["rows"] = ({ ids }) => [
  {
    text: `select "userId", "scopeKey", "muteUntil", "mentionsOnly", pinned from conversation_pref
      where "userId" = any($1) and "scopeKey" = any($2) order by "userId", "scopeKey"`,
    values: [[ids.member, ids.other, ids.banned], scopes(ids.member)],
  },
];

const of =
  (table: string, columns: string, order = `"userId"`): Case["rows"] =>
  ({ ids }) => [
    {
      text: `select ${columns} from ${table} where "userId" = any($1) order by ${order}`,
      values: [[ids.member, ids.other, ids.banned]],
    },
  ];

const NOTIFICATION = of(
  "notification_preference",
  `"userId", likes, comments, follows, mentions, reposts, system, matrix, "quietStart", "quietEnd", tz,
   "emailSecurity", "emailAnnouncements", "emailProduct", "emailDigest"`,
);

function write(endpoint: string, rows: Case["rows"], bodies: unknown[]): Case {
  const path = endpoint.split(" ")[1];
  return {
    endpoint,
    paths: [path],
    bodies,
    rows,
    before: reset,
    readers: [...WRITERS],
  };
}

function writes(): Case[] {
  const junk = ["", "nonsense", "null", "[]"];
  const conversation = (body: Record<string, unknown>) => ({
    scopeKey: "group:one",
    ...body,
  });
  return [
    write("PUT /api/preferences/email", NOTIFICATION, [
      {},
      { security: false },
      { announcements: false, product: true, digest: true },
      { digest: 1 },
      { product: true, other: true },
      ...junk,
    ]),
    write("PUT /api/preferences/notifications", NOTIFICATION, [
      {},
      { matrix: {} },
      {
        matrix: {
          social: { inapp: false },
          replies: { push: false, more: 1 },
          messages: {},
        },
      },
      {
        matrix: {
          follows: { inapp: false },
          system: { inapp: true, email: false },
        },
      },
      { matrix: { nothing: {} } },
      { matrix: { social: { inapp: "no" } } },
      { matrix: [] },
      { quietStart: null, quietEnd: 1439, tz: null },
      { quietStart: 1440 },
      { quietEnd: -1 },
      { quietStart: 1.5 },
      { tz: "x".repeat(40) },
      { tz: "x".repeat(41) },
      ...junk,
    ]),
    {
      endpoint: "GET /api/notifications/preferences",
      paths: ["/api/notifications/preferences"],
    },
    write("PUT /api/notifications/preferences", NOTIFICATION, [
      {},
      { likes: true },
      {
        likes: false,
        comments: false,
        follows: false,
        mentions: false,
        reposts: false,
        system: false,
      },
      { system: "no" },
      { more: true },
      ...junk,
    ]),
    {
      endpoint: "GET /api/preferences/presence",
      paths: ["/api/preferences/presence"],
    },
    write(
      "PUT /api/preferences/presence",
      of("user_profile", `"userId", "presenceVisibility", "presenceDetail"`),
      [
        {},
        { presenceVisibility: "nobody" },
        { presenceVisibility: "followers", presenceDetail: false },
        { presenceVisibility: "everyone" },
        { presenceDetail: 0 },
        ...junk,
      ],
    ),
    {
      endpoint: "GET /api/preferences/muted-words",
      paths: ["/api/preferences/muted-words"],
    },
    {
      endpoint: "PUT /api/preferences/muted-words",
      paths: ["/api/preferences/muted-words"],
      rows: of(
        "user_profile",
        `"userId", "mutedWords", "mutedWordExpiries" <> '{}' as ends`,
      ),
      before: reset,
      readers: [...WRITERS],
      bodies: () => {
        // Past the year from now an end is cut to it, which moves with the clock: none is here.
        const soon = Date.now() + 86_400_000;
        return [
          { words: [] },
          {
            words: [
              "  Spoiler ",
              "spoiler",
              "",
              "  ",
              "É".repeat(60),
              "2024",
              "10",
              "İ ΟΔΟΣ",
            ],
          },
          {
            words: ["a", "b"],
            expiries: { " A ": 1, b: soon + 0.5, c: soon, a: soon },
          },
          {
            words: ["2024", "x", "7"],
            expiries: { x: soon, 7: soon, "2024": soon },
          },
          { words: Array.from({ length: 150 }, (_, n) => `w${n}`) },
          { words: Array.from({ length: 401 }, () => "a") },
          { words: [1] },
          { words: ["a"], expiries: { a: "soon" } },
          { words: ["a"], expiries: [] },
          {},
          ...junk,
        ];
      },
    },
    {
      endpoint: "PUT /api/preferences/conversation",
      paths: ["/api/preferences/conversation"],
      rows: CONVERSATIONS,
      before: reset,
      readers: [...WRITERS],
      bodies: ({ ids }) => {
        const dm = (n: number) => `dm:${ids.member}-pc-${n}`;
        return [
          conversation({}),
          conversation({ muteUntil: null }),
          conversation({
            muteUntil: "2099-05-01T10:00:00.123Z",
            mentionsOnly: true,
          }),
          conversation({ muteUntil: "2099-05-01T10:00:00+01:00" }),
          conversation({ muteUntil: "tomorrow" }),
          conversation({ mentionsOnly: true }),
          { scopeKey: "space:new", mentionsOnly: false },
          conversation({ pinned: true }),
          conversation({ pinned: false }),
          // A sixth, one of the five again, one that waits in Requests, and one that is nobody's.
          { scopeKey: dm(5), pinned: true },
          { scopeKey: dm(0), pinned: true },
          {
            scopeKey: dm(0),
            pinned: true,
            muteUntil: null,
            mentionsOnly: true,
          },
          { scopeKey: dm(6), pinned: true },
          { scopeKey: dm(1), pinned: false },
          { scopeKey: "dm:not-mine", pinned: true },
          { scopeKey: "dm:not-mine", pinned: false },
          { scopeKey: "dm:not-mine", pinned: false, mentionsOnly: true },
          { scopeKey: "bad", pinned: true },
          {},
          ...junk,
        ];
      },
    },
    write(
      "POST /api/settings/game-assists",
      of(
        "game_assist_preference",
        `"userId", "holdToPress", "speedFloorPerMille", "calmVisuals", "colorSafe", "noTimedInput"`,
      ),
      [
        {},
        { holdToPress: false, speedFloor: 0.5 },
        {
          speedFloor: 0.6665,
          calmVisuals: true,
          colorSafe: true,
          noTimedInput: true,
        },
        { speedFloor: 0.4 },
        { speedFloor: "1" },
        ...junk,
      ],
    ),
  ];
}

/** Puts the member's and the other's preferences back. The admin has no row, so the first save makes one. */
const newRow =
  (table: string): Case["before"] =>
  async ({ db, ids }) => {
    await db.query(`delete from ${table} where "userId" = any($1)`, [
      [ids.admin, ids.banned],
    ]);
  };
const tableRows =
  (table: string, columns: string): Case["rows"] =>
  ({ ids }) => [
    {
      text: `select "userId", ${columns} from ${table} where "userId" = any($1) order by 1, 2`,
      values: [Object.values(ids)],
    },
  ];

const rowWrite = (
  endpoint: string,
  table: string,
  columns: string,
  bodies: Case["bodies"],
): Case => ({
  endpoint,
  paths: [endpoint.split(" ")[1]!],
  bodies,
  before: newRow(table),
  rows: tableRows(table, columns),
});

const keys = (overrides: unknown, singleKeys: unknown = "on") => ({
  singleKeys,
  overrides,
});

/** The keys, the looks and the layout. */
const looks: Case[] = [
  rowWrite(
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
  {
    endpoint: "GET /api/preferences/appearance",
    paths: ["/api/preferences/appearance"],
  },
  rowWrite(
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
  rowWrite(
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
    // Direct conversations to pin: seven the member is in, one of which waits in Requests.
    for (let n = 0; n < 7; n++) {
      const chat = `${member}-pc-${n}`;
      await put(world, "chat", [
        {
          id: chat,
          kind: "dm",
          dmKey: `${member}:pc${n}`,
          lastMessageAt: updatedAt,
        },
      ]);
      await put(world, "chat_member", [
        { id: `${chat}-1`, chatId: chat, userId: member, slot: 1 },
      ]);
    }
    await put(world, "message_request", [
      {
        id: `${member}-pr`,
        chatId: `${member}-pc-6`,
        senderId: other,
        recipientId: member,
        status: "pending",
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
    ...writes(),
    ...looks,
  ],
};
