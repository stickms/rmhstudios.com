import type pg from "pg";
import type { Case, Domain, Ids } from "./cases";

const readers = (ids: Ids) => [ids.member, ids.other, ids.admin, ids.banned];
const DAY = 86_400_000;

/** `member` earns by the day, `other` has five goals, `admin` none and no profile, `banned` spends more than it earns. */
async function goals(db: pg.Pool, ids: Ids) {
  const all = readers(ids);
  await db.query(`delete from savings_goal where "userId" = any($1)`, [all]);
  await db.query(
    `delete from coin_transaction where "entityType" = 'savings-case'`,
  );
  await db.query(
    `insert into user_profile (id, "userId", coins, "updatedAt") select i, i, c, now() from unnest($1::text[], $2::bigint[]) t(i, c) on conflict ("userId") do update set coins = excluded.coins`,
    [
      [ids.member, ids.other, ids.banned],
      ["1234", "0", "50"],
    ],
  );
  await db.query('delete from user_profile where "userId" = $1', [ids.admin]);
  const today = Math.floor(Date.now() / DAY) * DAY;
  let n = 0;
  for (const [age, amount, earned] of [
    [0, 500, true],
    [1, 700, true],
    [1, 100, false],
    [2, 333, true],
    [9, 41, true],
    [28, 9000, true],
    [29, 100000, true],
    [31, 100000, true],
  ] as const)
    for (const [user, way] of [
      [ids.member, earned],
      [ids.banned, !earned],
    ] as const)
      await db.query(
        `insert into coin_transaction (id, "senderId", "recipientId", amount, type, "entityType", "createdAt")
         values ($1, $2, $3, $4, 'REWARD', 'savings-case', $5)`,
        [
          `${ids.member}-net-${(n += 1)}`,
          way ? null : user,
          way ? user : null,
          amount,
          new Date(today - age * DAY + 1000),
        ],
      );
  const goal = (
    user: string,
    name: string,
    kind: string,
    item: string | null,
    target: number,
    minute: number,
    reached: string | null = null,
  ) =>
    db.query(
      `insert into savings_goal (id, "userId", kind, "itemId", title, "targetCoins", "createdAt", "reachedAt") values ($1, $2, $3, $4, $5, $6, $7, $8)`,
      [
        `${user}-goal-${name}`,
        user,
        kind,
        item,
        `Goal "${name}" 👍`,
        target,
        new Date(Date.UTC(2026, 0, 1, 0, minute)),
        reached,
      ],
    );
  await goal(ids.member, "far", "custom", null, 1_000_000, 0);
  await goal(ids.member, "near", "shop_item", "color.sunset", 2000, 1);
  await goal(ids.member, "done", "custom", null, 100, 1);
  await goal(ids.member, "old", "custom", null, 100, 2, "2026-01-02");
  for (let at = 0; at < 5; at += 1)
    await goal(ids.other, `n${at}`, "custom", null, 10 + at, at);
  await goal(ids.banned, "stalled", "custom", null, 500, 0);
  // Something of the item to sell.
  await db.query(
    `delete from listing where "itemId" in ('color.ocean', 'color.sunset') and kind = 'COSMETIC'`,
  );
  for (const [name, price, status] of [
    ["sold", 1, "SOLD"],
    ["dear", 900, "ACTIVE"],
    ["cheap", 450, "ACTIVE"],
  ] as const)
    await db.query(
      `insert into listing (id, kind, "sellerId", "priceCoins", status, "inventoryId", "itemId") values ($1, 'COSMETIC', $2, $3, $4, $1, 'color.ocean')`,
      [`${ids.member}-listing-${name}`, ids.other, price, status],
    );
}

const before: Case["before"] = ({ db, ids }) => goals(db, ids);
const rows: NonNullable<Case["rows"]> = ({ ids }) => [
  {
    text: `select "userId", kind, "itemId", title, "targetCoins", "reachedAt" is null as unreached from savings_goal where "userId" = any($1) order by 1, 4, 5, 2`,
    values: [readers(ids)],
  },
];

export const savings: Domain = {
  name: "savings",
  cases: [
    {
      endpoint: "GET /api/economy/savings-goals",
      paths: ["/api/economy/savings-goals"],
      before,
      rows,
      fresh: true,
    },
    {
      endpoint: "POST /api/economy/savings-goals",
      paths: ["/api/economy/savings-goals"],
      bodies: [
        { kind: "custom", title: "  A car 👍 ", targetCoins: 500, x: 1 },
        { kind: "custom", title: "x".repeat(80), targetCoins: 1_000_000 },
        { kind: "custom", title: "x".repeat(81), targetCoins: 5 },
        { kind: "custom", title: "  ", targetCoins: 5 },
        { kind: "custom", title: "a", targetCoins: 0 },
        { kind: "custom", title: "a", targetCoins: 1_000_001 },
        { kind: "custom", title: "a", targetCoins: 1.5 },
        { kind: "custom", title: "a" },
        { kind: "shop_item", itemId: "color.sunset" },
        { kind: "shop_item", itemId: "site.aurora" },
        { kind: "shop_item", itemId: "gone.item" },
        { kind: "shop_item", itemId: "" },
        { kind: "shop_item", itemId: "x".repeat(65) },
        { kind: "shop_item" },
        { kind: "market_cosmetic", itemId: "color.ocean" },
        { kind: "market_cosmetic", itemId: "color.sunset" },
        { kind: "market_cosmetic", itemId: "site.aurora" },
        { kind: "market_cosmetic", itemId: "gone.item" },
        { kind: "other", itemId: "color.ocean" },
        { itemId: "color.ocean" },
        {},
        [],
      ],
      before,
      rows,
    },
    {
      endpoint: "DELETE /api/economy/savings-goals/$id",
      paths: ({ ids }) =>
        [
          `${ids.member}-goal-near`,
          `${ids.other}-goal-n1`,
          "none",
        ].map((id) => `/api/economy/savings-goals/${id}`),
      before,
      rows,
    },
  ],
};
