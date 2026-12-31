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

const all = (ids: Parameters<NonNullable<Case["before"]>>[0]["ids"]) =>
  Object.values(ids);

/** Events, blocks and mutes that the lists read, and the switches that are put back before each write. */
async function extras(world: Parameters<NonNullable<Domain["seed"]>>[0]) {
  const { db, ids } = world;
  const { member, other, admin } = ids;
  const kinds = [
    "sign_in",
    "password_changed",
    "email_changed",
    "sign_out",
    "unknown",
    "method_connected",
  ];
  const details = [
    null,
    { providerId: "google", other: 1 },
    {
      providerIds: ["a", "", 5, "b".repeat(90)],
      oldHandle: "=old",
      newHandle: 'n"ew,\n',
    },
    { providerId: "", providerIds: [] },
    "text",
    { oldHandle: "@x" },
  ];
  await db.query('delete from security_event where "userId" = any($1)', [
    [member, other],
  ]);
  for (let n = 0; n < 75; n++) {
    await db.query(
      `insert into security_event ("userId", kind, device, "createdAt", "sessionId", "ipHash", detail)
       values ($1, $2, $3, $4, $5, $6, $7)`,
      [
        n % 9 ? member : other,
        kinds[n % 6],
        [null, "Chrome, Linux", "+1", 'a "b"'][n % 4],
        ago(n % 20),
        n % 3 ? null : "s-none",
        ["a", "b", null][n % 3],
        details[n % 6] === null ? null : JSON.stringify(details[n % 6]),
      ],
    );
  }
  const who = (n: number) => `${member}-blk-${n}`;
  for (let n = 0; n < 60; n++) {
    await put(world, "user", [
      {
        id: who(n),
        name:
          n === 3 ? "Deleted user" : n === 4 ? "100% _sure\\" : `Blocked ${n}`,
        handle: n === 3 ? null : `blk${member.slice(-6)}${n}`,
        updatedAt: new Date(),
      },
    ]);
    // Two of one moment, which their ids order.
    await db.query(
      `insert into user_block (id, "blockerId", "blockedId", "createdAt") values ($1, $2, $3, $4) on conflict do nothing`,
      [
        `${member}-b-${n}`,
        member,
        who(n),
        new Date(Date.UTC(2026, 0, 1, n >> 1)),
      ],
    );
    await db.query(
      `insert into user_mute (id, "muterId", "mutedId", "createdAt", "expiresAt") values ($1, $2, $3, $4, $5)
       on conflict do nothing`,
      [
        `${member}-m-${n}`,
        n % 10 ? member : admin,
        who(n),
        new Date(Date.UTC(2026, 0, 1, n >> 1)),
        [null, new Date("2099-01-01"), new Date("2020-01-01")][n % 3],
      ],
    );
  }
}

const OWN =
  (table: string, columns: string): Case["rows"] =>
  ({ ids }) => [
    {
      text: `select "userId", ${columns} from ${table} where "userId" = any($1) order by "userId"`,
      values: [all(ids)],
    },
  ];
const USERS: Case["rows"] = ({ ids }) => [
  {
    text: `select id, "playtimePrivacy"::text, "playtimeNoticeDismissedAt" from "user" where id = any($1) order by id`,
    values: [all(ids)],
  },
];

function writes(): Case[] {
  const junk = ["", "nonsense", "null", "[]"];
  const reset: Case["before"] = async ({ db, ids }) => {
    await db.query('delete from post_auto_delete where "userId" = any($1)', [
      [ids.other, ids.banned],
    ]);
    await db.query(
      `insert into post_auto_delete ("userId", months, "lastRunAt", "updatedAt") values ($1, 6, '2020-01-01', '2020-01-01')
       on conflict ("userId") do update set months = 6, "lastRunAt" = '2020-01-01'`,
      [ids.other],
    );
    await db.query(
      `update "user" set "playtimePrivacy" = 'followers', "playtimeNoticeDismissedAt" = null where id = any($1)`,
      [[ids.member, ids.other]],
    );
    await db.query(
      `update user_profile set "hideFromLeaderboards" = false, "readReceipts" = true, "typingIndicators" = false,
       "updatedAt" = '2020-01-01' where "userId" = any($1)`,
      [all(ids)],
    );
  };
  const write = (
    endpoint: string,
    rows: Case["rows"],
    bodies: unknown[],
  ): Case => ({
    endpoint,
    paths: [endpoint.split(" ")[1]],
    bodies: [...bodies, ...junk],
    before: reset,
    rows,
  });
  const read = (path: string): Case => ({
    endpoint: `GET ${path}`,
    paths: [path],
  });
  const blocked = (query: string) => `/api/settings/blocked?${query}`;
  const at = (time: string, id: string) =>
    Buffer.from(JSON.stringify({ t: time, i: id })).toString("base64url");
  return [
    write(
      "PUT /api/settings/auto-delete",
      OWN("post_auto_delete", `months, "lastRunAt"`),
      [
        { months: 3 },
        { months: 24 },
        { months: null },
        { months: 4 },
        { months: "3" },
        {},
      ],
    ),
    {
      endpoint: "GET /api/settings/blocked",
      paths: ({ ids }) => [
        blocked(""),
        blocked("tab=blocked"),
        blocked("tab=muted"),
        ...["blocked", "muted"].flatMap((tab) =>
          [`${ids.member}-b-31`, `${ids.member}-m-31`].map((id) =>
            blocked(`tab=${tab}&after=${at("2026-01-01T15:00:00.000Z", id)}`),
          ),
        ),
        blocked("q=blocked%201"),
        blocked("tab=muted&q=%20BLOCKED%202%20"),
        blocked("q=%40blk"),
        blocked("q=100%25%20_"),
        blocked("q=_"),
        blocked("q=%25"),
        blocked("q=%5C"),
        blocked("q=Deleted"),
        blocked("q=nobody-at-all"),
        blocked("q=%40"),
        blocked(`q=${"x".repeat(65)}`),
        blocked("tab=other"),
        blocked("after="),
        blocked(`after=${"x".repeat(201)}`),
      ],
      nodes: () => [blocked("after=not-a-cursor")],
    },
    read("/api/settings/leaderboard-privacy"),
    write(
      "PUT /api/settings/leaderboard-privacy",
      OWN("user_profile", `"hideFromLeaderboards"`),
      [
        { hidden: true },
        { hidden: false },
        { hidden: true, more: 1 },
        { hidden: 1 },
        {},
      ],
    ),
    read("/api/settings/playtime-privacy"),
    write("PUT /api/settings/playtime-privacy", USERS, [
      { playtimePrivacy: "private" },
      { playtimePrivacy: "public", more: 1 },
      { playtimePrivacy: "friends" },
      {},
    ]),
    write("POST /api/settings/playtime-privacy", USERS, [
      { dismissNotice: true },
      { dismissNotice: false },
      {},
    ]),
    read("/api/settings/read-receipts"),
    write(
      "PUT /api/settings/read-receipts",
      OWN("user_profile", `"readReceipts", "typingIndicators"`),
      [
        { readReceipts: false },
        { typingIndicators: true },
        { readReceipts: false, typingIndicators: false },
        { readReceipts: "no" },
        {},
      ],
    ),
    {
      ...read("/api/settings/play-limits/surfaces"),
      async before({ db, ids }) {
        await db.query(
          `insert into user_play_limits ("userId", "selfExcludedUntil", "updatedAt") values ($1, '2099-01-01', now()), ($2, '2020-01-01', now())
           on conflict do nothing`,
          [ids.member, ids.other],
        );
      },
    },
    {
      endpoint: "GET /api/settings/security/activity",
      paths: [
        "",
        "?filter=all",
        "?filter=sign-ins",
        "?filter=methods",
        "?filter=account",
        "?cursor=1",
        "?cursor=999999999999999999",
        "?filter=methods&cursor=40",
        "?filter=other",
        "?cursor=x",
        "?cursor=",
        `?cursor=${"1".repeat(19)}`,
      ].map((query) => `/api/settings/security/activity${query}`),
    },
    read("/api/settings/security/activity/export"),
  ];
}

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
    await extras(world);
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
    return {
      alt: `${ago(900, 30).toISOString()}|${at("alt-o59")}`,
    };
  },
  cases: [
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
    ...writes(),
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
      endpoint: "GET /api/feed/signal",
      paths: ["/api/feed/signal"],
      // Node asks for them in no order.
      anyOrder: ["lessAuthors", "mutedTags", "followedTags"],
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
  ],
};
