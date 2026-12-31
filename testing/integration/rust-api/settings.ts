import type { Case, Domain } from "./cases";
import { ago, put } from "./put";

const profile =
  (columns: string): Case["rows"] =>
  ({ ids }) => [
    {
      text: `select "userId", ${columns}, "updatedAt" from user_profile where "userId" = any($1) order by "userId"`,
      values: [Object.values(ids)],
    },
  ];
/** One member has no row yet: the first switch makes it. */
const start: Case["before"] = async ({ db, ids }) => {
  await db.query('delete from user_profile where "userId" = any($1)', [
    [ids.member, ids.admin],
  ]);
  await db.query(
    `insert into user_profile (id, "userId", "hideCountsOnMine", "showContentWarnings", "updatedAt") values ($1, $1, true, true, '2020-01-01')
     on conflict ("userId") do update set "hideCountsOnMine" = true, "hideCountsInFeed" = false, "showContentWarnings" = true, "updatedAt" = '2020-01-01'`,
    [ids.other],
  );
};

/** A save of one row of a table that has one for each member. The admin starts without. */
const put_ = (
  endpoint: string,
  table: string,
  columns: string,
  bodies: unknown[],
): Case => ({
  endpoint,
  paths: [endpoint.split(" ")[1]!],
  bodies,
  async before({ db, ids }) {
    await db.query(`delete from ${table} where "userId" = $1`, [ids.admin]);
  },
  rows: ({ ids }) => [
    {
      text: `select "userId", ${columns} from ${table} where "userId" = any($1) order by 1`,
      values: [Object.values(ids)],
    },
  ],
});

const noNotice: Case["before"] = async ({ db, ids }) => {
  await db.query(
    `update "user" set "playtimePrivacy" = 'public', "playtimeNoticeDismissedAt" = null, "updatedAt" = '2020-01-01' where id = any($1)`,
    [[ids.member, ids.other]],
  );
};

/** The member has a loosening that came due, the other one that waits, the admin none at all. */
const limits: Case["before"] = async ({ db, ids }) => {
  await db.query('delete from user_play_limits where "userId" = any($1)', [
    Object.values(ids),
  ]);
  await db.query(
    `insert into user_play_limits ("userId", "dailyCoinCap", "pendingCap", "pendingCapAt", "monthlySpendCap", "pendingSpendCap", "pendingSpendCapAt", "updatedAt")
     values ($1, 100, 200, '2020-01-01', 1000, null, '2020-01-01', '2020-01-01'),
            ($2, 100, 200, '2099-01-01', 1000, 2000, '2099-01-01', '2020-01-01')`,
    [ids.member, ids.other],
  );
};
const limitRows: Case["rows"] = ({ ids }) => [
  {
    text: `select "userId", "dailyCoinCap", "pendingCap", date_trunc('hour', "pendingCapAt") as daily_at, "monthlySpendCap", "pendingSpendCap", date_trunc('hour', "pendingSpendCapAt") as spend_at, date_trunc('hour', "selfExcludedUntil") as excluded, date_trunc('hour', "coolOffUntil") as cool from user_play_limits where "userId" = any($1) order by 1`,
    values: [Object.values(ids)],
  },
];

export const settings: Domain = {
  name: "settings",
  async seed(world) {
    const { member, other, admin, banned } = world.ids;
    const at = (name: string) => `${member}-${name}`;
    const updatedAt = new Date();
    const post = (id: string, more: Record<string, unknown>) => ({
      id: at(id),
      userId: member,
      content: "",
      updatedAt,
      ...more,
    });
    const two = ["/a.png", "/b.png"];
    await put(world, "rmheet", [
      // A few that cannot count: described, expired, deleted, without a picture.
      post("alt-none", {
        content: "\n \r\n  First \n second",
        imageUrls: two,
        createdAt: ago(400),
      }),
      post("alt-one", {
        content: `${"é".repeat(78)}👍 more`,
        imageUrls: two,
        imageAlts: ["x"],
        createdAt: ago(400),
      }),
      post("alt-blank", {
        content: `${"é".repeat(76)}   more`,
        imageUrls: two,
        imageAlts: ["x", " \u00a0\u2028"],
        createdAt: ago(100),
      }),
      post("alt-both", {
        imageUrls: two,
        imageAlts: ["x", "y", "z"],
        createdAt: ago(100),
      }),
      post("alt-over", {
        imageUrls: two,
        expiresAt: ago(1),
        createdAt: ago(200),
      }),
      post("alt-later", {
        imageUrls: two,
        expiresAt: ago(-1),
        createdAt: ago(200, 1),
        pinnedAt: updatedAt,
      }),
      post("alt-gone", {
        imageUrls: two,
        deletedAt: updatedAt,
        createdAt: ago(200),
      }),
      post("alt-kept", { content: "Kept", createdAt: ago(800) }),
      post("alt-saved", { content: "Saved", createdAt: ago(800) }),
      // One in six wants a description, so that a page is found in more than one batch.
      ...Array.from({ length: 150 }, (_, n) =>
        post(`alt-o${n}`, {
          userId: other,
          content: `Of ${n}`,
          imageUrls: ["/a.png"],
          imageAlts: n % 6 ? ["seen"] : [],
          createdAt: ago(900, n >> 1),
        }),
      ),
      ...Array.from({ length: 110 }, (_, n) =>
        post(`alt-a${n}`, {
          userId: admin,
          imageUrls: ["/a.png"],
          createdAt: ago(900, n),
        }),
      ),
      ...Array.from({ length: 20 }, (_, n) =>
        post(`alt-b${n}`, {
          userId: banned,
          imageUrls: ["/a.png"],
          createdAt: ago(900, n),
        }),
      ),
    ]);
    await put(world, "saved_item", [
      {
        id: at("alt-saved"),
        userId: member,
        entityType: "rmhark",
        entityId: at("alt-saved"),
      },
      {
        id: at("alt-saved2"),
        userId: other,
        entityType: "rmhark",
        entityId: at("alt-none"),
      },
    ]);
    await put(world, "post_lifecycle", [
      { postId: at("alt-kept"), userId: member, keepForever: true },
      { postId: at("alt-one"), userId: member, keepForever: false },
    ]);
    await put(world, "post_auto_delete", [
      { userId: member, months: 12, lastRunAt: ago(3), updatedAt },
      { userId: other, months: 3, updatedAt },
    ]);
    const forever = new Date("9999-12-31T00:00:00Z");
    const mute = (
      name: string,
      minutes: number,
      more: Record<string, unknown> = {},
    ) => ({
      userId: member,
      scopeKey: `post:${at(name)}`,
      muteUntil: forever,
      updatedAt: ago(1, minutes),
      ...more,
    });
    await put(world, "conversation_pref", [
      ...[
        "plain",
        "media",
        "followers",
        "private",
        "supporters",
        "circle",
        "paid",
        "bought",
        "warned",
        "deleted",
      ].map((name, n) => mute(name, n >> 1)),
      ...[
        "in-open",
        "in-closed",
        "in-off",
        "by-banned",
        "muted-word",
        "ended",
        "alt-none",
        "alt-one",
      ].map((name) => mute(name, 10, { muteUntil: ago(-3) })),
      mute("alt-blank", 11, { muteUntil: new Date("3000-01-01T00:00:00Z") }),
      mute("alt-both", 11, { muteUntil: new Date("2999-12-31T23:59:59.999Z") }),
      mute("alt-over", 11, { muteUntil: ago(1), mentionsOnly: true }),
      mute("alt-gone", 11, { muteUntil: null, mentionsOnly: true }),
      mute("alt-later", 11, { muteUntil: ago(1), pinned: true }),
      mute("alt-kept", 11, { muteUntil: null }),
      ...Array.from({ length: 40 }, (_, n) => mute(`no${n}`, 20 + (n >> 2))),
      mute("x", 1, { scopeKey: `dm:${at("x")}` }),
      ...["plain", "in-closed", "private", "paid"].map((name) =>
        mute(name, 1, { userId: admin }),
      ),
      ...["plain", "by-banned"].map((name) => mute(name, 1, { userId: other })),
      ...["plain", "media"].map((name) => mute(name, 1, { userId: banned })),
    ]);
    await put(
      world,
      "feed_signal",
      [
        ["less_author", other],
        ["less_author", admin],
        ["mute_tag", "rust"],
        ["follow_tag", "é"],
        ["other", "x"],
      ].map(([kind, targetId]) => ({ userId: member, kind, targetId })),
    );
    await put(world, "user_block", [
      { id: at("bl1"), blockerId: member, blockedId: other, createdAt: ago(3) },
      { id: at("bl2"), blockerId: member, blockedId: admin, createdAt: ago(3) },
      {
        id: at("bl3"),
        blockerId: member,
        blockedId: banned,
        createdAt: ago(1),
      },
    ]);
    await put(world, "user_mute", [
      { id: at("mu1"), muterId: member, mutedId: other, createdAt: ago(3) },
      {
        id: at("mu2"),
        muterId: member,
        mutedId: admin,
        createdAt: ago(2),
        expiresAt: ago(1),
      },
      {
        id: at("mu3"),
        muterId: member,
        mutedId: banned,
        createdAt: ago(1),
        expiresAt: ago(-9),
      },
    ]);
    await put(
      world,
      "security_event",
      Array.from({ length: 40 }, (_, n) => ({
        id: 900000000 + n,
        userId: member,
        kind: ["sign_in", "passkey_added", "handle_changed", "gone"][n % 4],
        device: n % 3 ? "Chrome on macOS" : null,
        ipHash: n % 5 ? "h" : null,
        sessionId: n % 7 ? null : "x",
        detail: JSON.stringify(
          [
            { providerId: "discord", token: "no" },
            {
              providerIds: ["a", 1, "", "é".repeat(90)],
              oldHandle: "o",
              newHandle: `${"x".repeat(79)}\u{1f600}`,
            },
            [1],
            {},
          ][n % 4],
        ),
        createdAt: ago(9, -n),
      })),
    );
    return {
      alt: `${ago(900, 30).toISOString()}|${at("alt-o59")}`,
    };
  },
  cases: [
    {
      endpoint: "GET /api/settings/auto-delete",
      paths: [
        "",
        "?preview=3",
        "?preview=6",
        "?preview=12",
        "?preview=24",
        "?preview=0x3",
        "?preview=%203%20",
        "?preview=4",
        "?preview=",
        "?preview=3.5",
        "?preview=x",
        "?preview=x&preview=3",
        "?preview=-3",
        "?preview=1e999",
      ].map((query) => `/api/settings/auto-delete${query}`),
    },
    {
      endpoint: "GET /api/settings/missing-alt-text",
      paths: ({ ids, seeded }) => {
        const after = (cursor: string) =>
          `?after=${encodeURIComponent(cursor)}`;
        return [
          "",
          after(seeded.alt!),
          after(`${ago(900, 71).toISOString()}|x`),
          after("2024-01-01|x"),
          after("2099-01-01T00:00:00Z|x|y"),
          after("|x"),
          after("x|x"),
          after("2024-01-01|"),
          after("2024-01-01"),
          after("2024-13-01|x"),
          after(`2024-01-01|${"x".repeat(64)}`),
          after(`2024-01-01|${"x".repeat(65)}`),
          after(`2024-01-01|${"x".repeat(200)}`),
          "?after=",
          `?after=x&${after("2024-01-01|x").slice(1)}`,
        ].map((query) =>
          `/api/settings/missing-alt-text${query}&v=${ids.member}`.replace(
            /text&/,
            "text?",
          ),
        );
      },
    },
    {
      endpoint: "GET /api/settings/muted-conversations",
      paths: ({ ids }) =>
        [
          "",
          "?cursor=",
          `?cursor=post:${ids.member}-plain`,
          `?cursor=post:${ids.member}-in-off`,
          // This one is no longer muted, and Node then skips the one after it.
          `?cursor=post:${ids.member}-alt-later`,
          `?cursor=post:${ids.member}-no39`,
          "?cursor=post:nothing",
          `?cursor=dm:${ids.member}-x`,
          `?cursor=${"x".repeat(80)}`,
          `?cursor=${"x".repeat(81)}`,
        ].map((query) => `/api/settings/muted-conversations${query}`),
    },
    {
      endpoint: "GET /api/settings/content-warnings",
      paths: ["/api/settings/content-warnings"],
      before: start,
    },
    {
      endpoint: "POST /api/settings/content-warnings",
      paths: ["/api/settings/content-warnings"],
      bodies: [
        { showContentWarnings: true },
        { showContentWarnings: false, more: 1 },
        { showContentWarnings: "true" },
        {},
      ],
      before: start,
      rows: profile('"showContentWarnings"'),
    },
    {
      endpoint: "GET /api/settings/quiet-counts",
      paths: ["/api/settings/quiet-counts"],
      before: start,
    },
    {
      endpoint: "PUT /api/settings/quiet-counts",
      paths: ["/api/settings/quiet-counts"],
      bodies: [
        { hideCountsInFeed: true },
        { hideCountsOnMine: false },
        { hideCountsOnMine: true, hideCountsInFeed: true },
        { hideCountsOnMine: null },
        { hideCountsOnMine: true, more: 1 },
        {},
      ],
      before: start,
      rows: profile('"hideCountsOnMine", "hideCountsInFeed"'),
    },
    {
      endpoint: "GET /api/settings/alt-text",
      paths: ["/api/settings/alt-text"],
    },
    {
      endpoint: "POST /api/settings/alt-text",
      paths: ["/api/settings/alt-text"],
      bodies: [
        { requireAltText: true },
        { requireAltText: false },
        { requireAltText: 1 },
      ],
      rows: ({ ids }) => [
        {
          text: 'select id, "requireAltText", "updatedAt" from "user" where id = any($1) order by id',
          values: [Object.values(ids)],
        },
      ],
    },

    put_(
      "PUT /api/settings/auto-delete",
      "post_auto_delete",
      'months, "lastRunAt", "updatedAt"',
      [
        { months: 3 },
        { months: 24 },
        { months: null },
        { months: 4 },
        { months: "3" },
        {},
      ],
    ),
    put_(
      "POST /api/settings/game-assists",
      "game_assist_preference",
      '"holdToPress", "speedFloorPerMille", "calmVisuals", "colorSafe", "noTimedInput"',
      [
        {},
        { speedFloor: 0.5005 },
        { holdToPress: true, colorSafe: false },
        { speedFloor: 0.4 },
        { calmVisuals: 1 },
      ],
    ),
    {
      endpoint: "GET /api/settings/leaderboard-privacy",
      paths: ["/api/settings/leaderboard-privacy"],
    },
    {
      endpoint: "PUT /api/settings/leaderboard-privacy",
      paths: ["/api/settings/leaderboard-privacy"],
      bodies: [{ hidden: true }, { hidden: false }, { hidden: true, x: 1 }, {}],
      before: start,
      rows: profile('"hideFromLeaderboards"'),
    },
    {
      endpoint: "GET /api/settings/read-receipts",
      paths: ["/api/settings/read-receipts"],
    },
    {
      endpoint: "PUT /api/settings/read-receipts",
      paths: ["/api/settings/read-receipts"],
      bodies: [
        { readReceipts: false },
        { typingIndicators: false, x: 1 },
        { readReceipts: null },
        {},
      ],
      before: start,
      rows: profile('"readReceipts", "typingIndicators"'),
    },
    {
      endpoint: "GET /api/settings/playtime-privacy",
      paths: ["/api/settings/playtime-privacy"],
    },
    ...[
      ["PUT", [{ playtimePrivacy: "private" }, { playtimePrivacy: "all" }, {}]],
      ["POST", [{ dismissNotice: true }, { dismissNotice: false }, {}]],
    ].map(([method, bodies]): Case => ({
      endpoint: `${method as string} /api/settings/playtime-privacy`,
      paths: ["/api/settings/playtime-privacy"],
      bodies: bodies as unknown[],
      before: noNotice,
      rows: ({ ids }) => [
        {
          text: 'select id, "playtimePrivacy", "playtimeNoticeDismissedAt", "updatedAt" from "user" where id = any($1) order by id',
          values: [Object.values(ids)],
        },
      ],
    })),
    {
      endpoint: "GET /api/settings/play-limits",
      paths: ["/api/settings/play-limits"],
      before: limits,
      rows: limitRows,
    },
    {
      endpoint: "POST /api/settings/play-limits",
      paths: ["/api/settings/play-limits"],
      bodies: [
        { dailyCoinCap: 50 },
        { dailyCoinCap: 5000 },
        { dailyCoinCap: null },
        { monthlySpendCap: 100 },
        { monthlySpendCap: 9000 },
        { monthlySpendCap: null },
        { cancelPendingSpendCap: true },
        { excludeForDays: 1 },
        { excludeForDays: 365, coolOffForDays: 30, dailyCoinCap: 1 },
        { monthlySpendCap: 500, cancelPendingSpendCap: true },
        { dailyCoinCap: 0 },
        { monthlySpendCap: 99 },
        { coolOffForDays: 31 },
        { cancelPendingSpendCap: false },
        {},
      ],
      before: limits,
      rows: limitRows,
      // Days from the moment of asking.
      unstable: [
        "selfExcludedUntil",
        "coolOffUntil",
        "pendingCapAt",
        "pendingSpendCapAt",
      ],
    },
    {
      endpoint: "GET /api/settings/play-limits/surfaces",
      paths: ["/api/settings/play-limits/surfaces"],
    },
    {
      endpoint: "GET /api/settings/blocked",
      paths: ({ ids }) =>
        [
          "",
          "?tab=blocked",
          "?tab=muted",
          "?tab=x",
          "?q=%40bl",
          "?q=%25",
          "?tab=muted&q=%20Bl%20",
          `?q=${"x".repeat(65)}`,
          "?after=",
          "?after=x",
          `?after=${Buffer.from(JSON.stringify({ t: "2020-01-01T00:00:00.000Z", i: ids.member })).toString("base64url")}`,
          `?tab=muted&after=${Buffer.from(JSON.stringify({ t: ago(2).toISOString(), i: "x" })).toString("base64url")}`,
        ].map((query) => `/api/settings/blocked${query}`),
    },
    {
      endpoint: "GET /api/settings/security/activity",
      paths: [
        "",
        "?filter=all",
        "?filter=sign-ins",
        "?filter=methods",
        "?filter=account",
        "?filter=x",
        "?cursor=900000040",
        "?cursor=0",
        "?cursor=x",
        `?cursor=${"9".repeat(19)}`,
      ].map((query) => `/api/settings/security/activity${query}`),
    },
  ],
};
