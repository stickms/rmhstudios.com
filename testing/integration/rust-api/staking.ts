import type pg from "pg";
import type { Domain, Ids } from "./cases";

const readers = (ids: Ids) => [ids.member, ids.other, ids.admin, ids.banned];

/** `member` has a plain vault, `other` one that reinvests, `admin` none and no profile, `banned` an empty one. */
async function vaults(db: pg.Pool, ids: Ids) {
  const all = readers(ids);
  await db.query(
    `delete from coin_transaction where "entityType" = 'staking' and ("senderId" = any($1) or "recipientId" = any($1))`,
    [all],
  );
  await db.query(`delete from coin_stake where "userId" = any($1)`, [all]);
  await db.query(`delete from user_play_limits where "userId" = any($1)`, [
    all,
  ]);
  await db.query(
    `insert into user_profile (id, "userId", coins, "updatedAt") select i, i, c, now() from unnest($1::text[], $2::bigint[]) t(i, c) on conflict ("userId") do update set coins = excluded.coins`,
    [
      [ids.member, ids.other, ids.banned],
      ["1000000", "500", "20"],
    ],
  );
  await db.query('delete from user_profile where "userId" = $1', [ids.admin]);
  // A month old, so that a few seconds between the two servers earn nothing.
  await db.query(
    `insert into coin_stake (id, "userId", principal, accrued, "autoReinvest", "lastAccrued", "updatedAt")
     select i || '-stake', i, p, a, r, now() - interval '30 days', now()
     from unnest($1::text[], $2::bigint[], $3::bigint[], $4::boolean[]) t(i, p, a, r)`,
    [
      [ids.member, ids.other, ids.banned],
      ["1000000", "1000000", "0"],
      ["0", "5", "0"],
      [false, true, false],
    ],
  );
}

const before = ({ db, ids }: { db: pg.Pool; ids: Ids }) => vaults(db, ids);
const rows: NonNullable<Domain["cases"][number]["rows"]> = ({ ids }) => [
  {
    text: `select "userId", principal, accrued, "autoReinvest", "lastAccrued" > now() - interval '1 day' as touched from coin_stake where "userId" = any($1) order by 1`,
    values: [readers(ids)],
  },
  {
    text: `select "userId", coins from user_profile where "userId" = any($1) order by 1`,
    values: [readers(ids)],
  },
  {
    text: `select "senderId", "recipientId", amount, type, note, "entityType", "entityId", "idempotencyKey" from coin_transaction where "entityType" = 'staking' and ("senderId" = any($1) or "recipientId" = any($1)) order by 1, 2, 3`,
    values: [readers(ids)],
  },
];

const amounts = [
  { amount: 1 },
  { amount: 500 },
  { amount: 501 },
  { amount: 1000000 },
  { amount: 1009863 },
  { amount: 10000000000000 },
  { amount: 10000000000001 },
  { amount: 9999999000000 },
  { amount: 0 },
  { amount: -1 },
  { amount: 1.5 },
  { amount: "1" },
  { amount: null },
  {},
  [],
  '{"amount":1e999}',
  { amount: 2, more: true },
];

export const staking: Domain = {
  name: "staking",
  cases: [
    { endpoint: "GET /api/staking", paths: ["/api/staking"], before },
    {
      endpoint: "POST /api/staking/deposit",
      paths: ["/api/staking/deposit"],
      bodies: amounts,
      before,
      rows,
    },
    {
      endpoint: "POST /api/staking/withdraw",
      paths: ["/api/staking/withdraw"],
      bodies: amounts,
      before,
      rows,
    },
    {
      endpoint: "POST /api/staking/settings",
      paths: ["/api/staking/settings"],
      bodies: [
        { autoReinvest: true },
        { autoReinvest: false },
        { autoReinvest: 1 },
        {},
        "x",
      ],
      before,
      rows,
    },
  ],
};
