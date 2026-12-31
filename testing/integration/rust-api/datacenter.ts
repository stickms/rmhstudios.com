import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const PATH = "/api/datacenter/compute";
const month = () => new Date().toISOString().slice(0, 7);
const everyone = ({ ids }: World) => Object.values(ids);

interface Start {
  coins: number;
  /** Grants held this month already. */
  held?: number;
  /** The budget for a month the member set. */
  cap?: number;
  /** A `burst` bought in this very minute. */
  replay?: true;
}

/** Each reader with these coins and nothing bought. */
const begin =
  ({ coins, held = 0, cap, replay }: Start) =>
  async (world: World) => {
    const { db } = world;
    const who = everyone(world);
    // Far from the turn of a minute, which the key of a purchase holds.
    const left = 60_000 - (Date.now() % 60_000);
    if (left < 3_000) await new Promise((done) => setTimeout(done, left + 50));
    for (const table of ["compute_grant", "user_play_limits"])
      await db.query(`delete from ${table} where "userId" = any($1)`, [who]);
    await db.query(`delete from coin_transaction where "senderId" = any($1)`, [who]);
    await db.query(`delete from notification where "userId" = any($1) and "entityType" = 'spend-budget'`, [who]);
    for (const id of who) {
      await db.query(
        `insert into user_profile (id, "userId", coins, "updatedAt") values ($1, $2, $3, now())
         on conflict ("userId") do update set coins = $3`,
        [`${id}-dc-profile`, id, coins],
      );
      await insert(
        db,
        "compute_grant",
        Array.from({ length: held }, (_, n) => ({
          id: `${id}-grant${n}`,
          userId: id,
          month: month(),
          aiMicros: 250_000,
          imageGens: 10,
          librarySlots: 0,
          coinsPaid: 500,
        })),
      );
      if (cap !== undefined)
        await insert(db, "user_play_limits", [
          { userId: id, monthlySpendCap: cap, createdAt: "2026-01-01", updatedAt: "2026-01-01" },
        ]);
      if (replay)
        await db.query(
          `insert into coin_transaction (id, "senderId", amount, type, "idempotencyKey")
           values ($1, $2, 500, 'PURCHASE', $3)`,
          [`${id}-replay`, id, `compute:${id}:burst:${Math.floor(Date.now() / 60_000)}`],
        );
    }
  };

const rows = (world: World) => {
  const values = [everyone(world)];
  return [
    {
      text: `select "userId", month, "aiMicros", "imageGens", "librarySlots", "coinsPaid" from compute_grant
        where "userId" = any($1) order by "userId", "coinsPaid", "aiMicros"`,
      values,
    },
    {
      text: `select "senderId", "recipientId", amount, type, note, "entityType", "entityId",
        regexp_replace("idempotencyKey", ':[0-9]+$', '') as key from coin_transaction
        where "senderId" = any($1) order by "senderId", amount`,
      values,
    },
    { text: `select "userId", coins from user_profile where "userId" = any($1) order by "userId"`, values },
    {
      text: `select "userId", "spendNoticeMonth" from user_play_limits where "userId" = any($1) order by "userId"`,
      values,
    },
    {
      text: `select "userId", type, "entityType", "entityId", preview, "previewKey", "previewParams", link
        from notification where "userId" = any($1) and "entityType" = 'spend-budget' order by "userId"`,
      values,
    },
  ];
};

const buy = (start: Start, bodies: unknown[]): Case => ({
  endpoint: `POST ${PATH}`,
  paths: [PATH],
  before: begin(start),
  rows,
  bodies,
  readers: ["nobody", "member", "banned"],
});

export const datacenter: Domain = {
  name: "datacenter",
  async seed({ db, ids }) {
    await insert(db, "ai_usage", [
      { userId: ids.member, task: "t", provider: "p", model: "m", costMicros: 1234567, createdAt: new Date().toISOString() },
      { userId: null, task: "t", provider: "p", model: "m", costMicros: 999, createdAt: "2025-01-01" },
    ].map((row, n) => ({ id: 900_000_000 + n, ...row })));
    await insert(db, "image_gen_budget", [
      { day: `${month()}-01`, count: 41 },
      { day: `user:${ids.member}:${month()}-01`, count: 7 },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: `GET ${PATH}`,
      paths: [PATH],
      before: begin({ coins: 100, held: 3 }),
    },
    buy({ coins: 10_000 }, [
      { packId: "burst" },
      { packId: "rack" },
      { packId: "hall" },
      { packId: "burst", extra: true },
      { packId: "nope" },
      { packId: "" },
      { packId: "x".repeat(25) },
      { packId: 1 },
      {},
      "null",
    ]),
    buy({ coins: 499 }, [{ packId: "burst" }]),
    buy({ coins: 500 }, [{ packId: "burst" }]),
    buy({ coins: 10_000, held: 9 }, [{ packId: "burst" }]),
    buy({ coins: 10_000, held: 10 }, [{ packId: "burst" }, { packId: "nope" }]),
    buy({ coins: 10_000, replay: true }, [{ packId: "burst" }, { packId: "rack" }]),
    buy({ coins: 10_000, cap: 499 }, [{ packId: "burst" }]),
    buy({ coins: 10_000, cap: 600 }, [{ packId: "burst" }]),
  ],
};
