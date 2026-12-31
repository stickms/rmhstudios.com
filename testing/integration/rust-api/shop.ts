import type { Case, Domain, World } from "./cases";

const id = ({ ids }: World, name: string) => `${ids.member}-${name}`;

/** `admin` has more coins than a number holds, and `banned` has no profile. */
const purses: Case["before"] = async ({ db, ids }) => {
  await db.query(
    `insert into user_profile (id, "userId", coins, "updatedAt") select i, i, c, now() from unnest($1::text[], $2::bigint[]) t(i, c) on conflict ("userId") do update set coins = excluded.coins`,
    [
      [ids.member, ids.other, ids.admin],
      ["1234", "0", "9007199254740995"],
    ],
  );
  await db.query('delete from user_profile where "userId" = $1', [ids.banned]);
};

/** Items of the shop, owned, worn, not owned, sold no more. */
export const shop: Domain = {
  name: "shop",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const all = async (sql: string, rows: unknown[][]) => {
      for (const row of rows) await db.query(sql, row);
    };
    await db.query(
      `insert into user_inventory (id, "userId", "itemId", kind, equipped) select $1 || i, $2, i, 'BADGE', i = any($4) from unnest($3::text[]) i on conflict do nothing`,
      [
        id(world, "shop"),
        member,
        ["color.sunset", "color.ocean", "site.aurora", "gone.item"],
        ["color.ocean", "gone.item"],
      ],
    );
    // Half of today's window, whichever day the test runs on.
    await db.query(
      `insert into user_inventory (id, "userId", "itemId", kind) select $1 || i, $2, i, 'BADGE' from unnest($3::text[]) i on conflict do nothing`,
      [
        id(world, "today"),
        other,
        (await import("@/lib/shop/daily-shop"))
          .dailyFeaturedIds(new Date().toISOString().slice(0, 10))
          .filter((_, at) => at % 2 === 0),
      ],
    );
    const loadouts: [string, string[] | null][] = [
      ["b", ["color.ocean", "gone.item"]],
      ["a", ["color.ocean", "gone.item", "not.owned", "badge.star"]],
      ["c", ["color.ocean"]],
      ["d", ["color.sunset", "color.ocean"]],
      ["e", []],
      ["f", null],
      ["g", ["color.ocean", "color.ocean"]],
      ['h "É"', ["not.owned"]],
      ["i", []],
      ["j", []],
      ["k", []],
    ];
    await all(
      `insert into loadout_preset (id, "userId", name, "itemIds", "createdAt", "updatedAt") values ($1, $2, $3, $4, $5, now()) on conflict do nothing`,
      loadouts.map(([name, items], at) => [
        id(world, `loadout-${name}`),
        member,
        name,
        items,
        // Three at one moment.
        new Date(Date.UTC(2026, 0, 1, 0, Math.max(0, at - 2))),
      ]),
    );
    const wishes: [string, string, number | null][] = [
      ["shop_item", "color.sunset", 50],
      ["shop_item", "gone.item", null],
      ["market_cosmetic", "color.ocean", 1],
      ["market_cosmetic", "gone.item", null],
      ["creator_builds", other, null],
      ["creator_builds", admin, null],
      ["creator_builds", id(world, "nameless"), null],
      ["creator_builds", id(world, "handle"), null],
      ["creator_builds", id(world, "empty"), null],
      ["creator_builds", "nobody-at-all", null],
      ["something_else", "color.sunset", null],
    ];
    await all(
      `insert into "user" (id, name, email, handle, "updatedAt") values ($1, $2, $1 || '@example.test', $3, now()) on conflict do nothing`,
      [
        [id(world, "nameless"), null, null],
        [id(world, "handle"), null, id(world, "handle").slice(-20)],
        [id(world, "empty"), "", null],
      ],
    );
    await all(
      `insert into wishlist_entry (id, "userId", "entityType", "entityId", "targetPrice", "createdAt") values ($1, $2, $3, $4, $5, $6) on conflict do nothing`,
      wishes.map(([type, entity, price], at) => [
        id(world, `wish-${at}`),
        member,
        type,
        entity,
        price,
        new Date(Date.UTC(2026, 0, 1, at)),
      ]),
    );
    // Those of an earlier run come to the same sums, and what is equal is in no order.
    await db.query(
      `delete from coin_transaction where id ~ '-(tip|tx)[0-9]+$' and id not like $1`,
      [`${member}-%`],
    );
    // Tips to twenty-four, so that the last fall off: one hidden, one banned, one leaving, one of long ago, a fee.
    await db.query(
      `insert into "user" (id, name, email, "updatedAt", "deletionScheduledAt") select $1 || n, 'Tipped ' || n, $1 || n || '@example.test', now(), case when n = 4 then now() + interval '1 day' end from generate_series(1, 24) n on conflict do nothing`,
      [id(world, "tipped")],
    );
    await db.query(
      `insert into user_profile (id, "userId", "displayName", "hideFromLeaderboards", "updatedAt") values ($1, $1, 'Hidden', true, now()), ($2, $2, 'Shown "É"', false, now()) on conflict do nothing`,
      [id(world, "tipped3"), id(world, "tipped5")],
    );
    const tip = `insert into coin_transaction (id, "senderId", "recipientId", amount, type, "createdAt") `;
    await db.query(
      `${tip} select $1 || n, $2, $3 || n, 9000000000 + n * 10, 'TIP', now() - interval '1 hour' from generate_series(1, 24) n on conflict do nothing`,
      [id(world, "tip"), admin, id(world, "tipped")],
    );
    await all(
      `${tip} values ($1, $2, $3, $4, $5::text::"CoinTxnType", now() - $6::interval) on conflict do nothing`,
      [
        [id(world, "tx1"), member, other, "9100000000", "TIP", "8 days"],
        [id(world, "tx2"), member, other, "9000000500", "TIP", "2 days"],
        [id(world, "tx3"), member, banned, "9900000000", "TIP", "2 days"],
        [id(world, "tx4"), member, null, "9900000000", "TIP", "2 days"],
        [id(world, "tx6"), member, admin, "9900000000", "PURCHASE", "2 days"],
        [
          id(world, "tx7"),
          other,
          id(world, "tipped9"),
          "9007199254740993",
          "TIP",
          "2 days",
        ],
      ],
    );
    await db.query(
      `insert into gift_membership (id, "userId", tier, "expiresAt") values ($1, $2, 'pro', now() + interval '1 day') on conflict do nothing`,
      [id(world, "gift"), other],
    );
    return {};
  },
  cases: [
    { endpoint: "GET /api/coins", paths: ["/api/coins"], before: purses },
    {
      endpoint: "GET /api/store/membership",
      paths: ["/api/store/membership"],
    },
    { endpoint: "GET /api/shop", paths: ["/api/shop"], before: purses },
    {
      endpoint: "GET /api/shop/daily",
      paths: ["/api/shop/daily"],
      before: purses,
    },
    { endpoint: "GET /api/shop/loadouts", paths: ["/api/shop/loadouts"] },
    { endpoint: "GET /api/wishlist", paths: ["/api/wishlist"] },
    {
      endpoint: "GET /api/tips/leaderboard",
      paths: ["", "?range=all", "?range=week", "?range=x&range=all"].map(
        (query) => `/api/tips/leaderboard${query}`,
      ),
    },
  ],
};
