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
    { endpoint: "GET /api/feed/signal", paths: ["/api/feed/signal"] },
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
