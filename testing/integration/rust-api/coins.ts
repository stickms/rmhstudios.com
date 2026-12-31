import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const users = ({ ids }: World) => [ids.member, ids.other, ids.admin, ids.banned];

/** Profiles as a case wants them: coins, whether the pet is owned. `null` is no profile. */
export async function purses(
  world: World,
  wanted: [keyof World["ids"], string | null, boolean?][],
) {
  for (const [who, coins, pet] of wanted) {
    const id = world.ids[who];
    if (coins === null)
      await world.db.query('delete from user_profile where "userId" = $1', [id]);
    else
      await world.db.query(
        `insert into user_profile (id, "userId", coins, "hasProfilePet", "updatedAt") values ($2, $1, $3, $4, now())
         on conflict ("userId") do update set coins = excluded.coins, "hasProfilePet" = excluded."hasProfilePet"`,
        [id, `purse-${id}`, coins, Boolean(pet)],
      );
  }
}

/** What the ledger and the profiles of the readers hold for one kind of movement. */
export const money = (world: World, entityType: string) => [
  {
    text: `select "userId", coins::text, "hasProfilePet" from user_profile where "userId" = any($1) order by 1`,
    values: [users(world)],
  },
  {
    text: `select "senderId", "recipientId", amount::text, type::text, note, "entityType", "entityId",
             "idempotencyKey" is null as "noKey" from coin_transaction
           where "entityType" = $2 and ("senderId" = any($1) or "recipientId" = any($1))
           order by 1, 2, 3, 4, 7`,
    values: [users(world), entityType],
  },
];

const forgetLedger = (world: World, entityType: string) =>
  world.db.query(
    `delete from coin_transaction where "entityType" = $2 and ("senderId" = any($1) or "recipientId" = any($1))`,
    [users(world), entityType],
  );

/** A budget for the month, or none. */
export async function budget(
  world: World,
  caps: Partial<Record<keyof World["ids"], number>>,
) {
  await world.db.query('delete from user_play_limits where "userId" = any($1)', [
    users(world),
  ]);
  await world.db.query(
    `delete from notification where "entityType" = 'spend-budget' and "userId" = any($1)`,
    [users(world)],
  );
  // What other domains' seeds spent this month would be over any budget.
  await world.db.query(
    `delete from coin_transaction where "senderId" = any($1) and type::text in ('PURCHASE', 'TIP', 'GIFT', 'MEMBERSHIP', 'MARKET')`,
    [Object.keys(caps).map((who) => world.ids[who as keyof World["ids"]])],
  );
  for (const [who, cap] of Object.entries(caps))
    await world.db.query(
      `insert into user_play_limits ("userId", "monthlySpendCap", "updatedAt") values ($1, $2, now())`,
      [world.ids[who as keyof World["ids"]], cap],
    );
}

export const notices = (world: World) => [
  {
    text: `select "userId", type::text, "entityType", "entityId", preview, "previewKey", "previewParams", link, read
           from notification where "entityType" = 'spend-budget' and "userId" = any($1) order by 1`,
    values: [users(world)],
  },
  {
    text: `select "userId", "monthlySpendCap", "spendNoticeMonth" from user_play_limits where "userId" = any($1) order by 1`,
    values: [users(world)],
  },
];

const claimCase: Case = {
  endpoint: "POST /api/coins/claim",
  paths: ["/api/coins/claim"],
  async before(world) {
    // One who has run dry, one who has not, one with no profile yet.
    await purses(world, [
      ["member", "9"],
      ["other", "10"],
      ["admin", null],
      ["banned", "0"],
    ]);
    await forgetLedger(world, "daily-claim");
  },
  rows: (world) => money(world, "daily-claim"),
};

const BUYING: unknown[] = [
  { item: "profile-pet" },
  { item: "profile-pet", price: 1 },
  { item: "x" },
  { item: null },
  {},
  null,
  [],
  '"profile-pet"',
  "7",
  "true",
  "1e999",
  "{",
  "",
];

const purchase = (
  caps: Parameters<typeof budget>[1],
  bodies: unknown[],
): Case => ({
  endpoint: "POST /api/coins/purchase",
  paths: ["/api/coins/purchase"],
  bodies,
  async before(world) {
    await purses(world, [
      ["member", "1234"],
      ["other", "49"],
      ["admin", "100", true],
      ["banned", "100"],
    ]);
    await forgetLedger(world, "profile-item");
    await budget(world, caps);
  },
  rows: (world) => [...money(world, "profile-item"), ...notices(world)],
});

export const coins: Domain = {
  name: "coins",
  async seed(world) {
    const { db, ids } = world;
    const now = new Date();
    /** A moment of the month `back` months ago. */
    const at = (back: number, day: number) =>
      new Date(
        Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - back, day, 1, 2, 3),
      ).toISOString();
    const row = (n: number, more: Record<string, unknown>) => ({
      id: `${ids.member}-st${n}`,
      amount: 10 + n,
      type: "REWARD",
      createdAt: at(2, 1 + n),
      ...more,
    });
    const me = ids.member;
    await insert(db, "coin_transaction", [
      row(0, { recipientId: me }),
      row(1, { senderId: me, type: "PURCHASE", note: "a, \"quoted\"\nnote 👍" }),
      row(2, { senderId: me, recipientId: ids.other, type: "TIP", note: "=1+1" }),
      row(3, { senderId: ids.other, recipientId: me, type: "GIFT", note: "-x" }),
      row(4, { senderId: me, type: "WAGER", note: "@here" }),
      row(5, { recipientId: me, type: "WAGER" }),
      row(6, { senderId: ids.admin, recipientId: me, type: "MARKET", note: "\tt" }),
      row(7, { senderId: me, recipientId: me, type: "ADMIN", note: "" }),
      // Two at one moment, one huge, one the month after and one the month before.
      row(8, { recipientId: me, createdAt: at(2, 9) }),
      row(9, { recipientId: me, createdAt: at(2, 9), amount: "9007199254740993" }),
      row(10, { recipientId: me, createdAt: at(1, 3) }),
      row(11, { senderId: me, type: "MEMBERSHIP", createdAt: at(3, 3) }),
    ]);
    const month = (back: number) => at(back, 1).slice(0, 7);
    return {
      coinsMonth: month(2),
      coinsLast: month(1),
      coinsNow: month(0),
      coinsNext: month(-1),
    };
  },
  cases: [
    {
      endpoint: "GET /api/coins/statement",
      paths: ({ seeded }) => {
        const { coinsMonth: month, coinsLast: last } = seeded;
        const { coinsNow: current, coinsNext: next } = seeded;
        return [
          `month=${month}`,
          `month=${month}&format=csv`,
          `month=${month}&format=json`,
          `month=${last}`,
          `month=${current}`,
          `month=${current}&format=csv`,
          `month=${next}`,
          `month=${next}&format=csv`,
          "month=2019-01",
          "month=0000-01",
          "month=0099-05",
          `month=${month}&format=x`,
          "month=2026-13",
          "month=2026-00",
          "month=2026-1",
          "month=2026-01-01",
          "month=",
          "",
          `month=x&month=${month}`,
          `month=${month}&month=x`,
        ].map((query) => `/api/coins/statement?${query}`);
      },
    },
    claimCase,
    purchase({}, BUYING),
    // Over the month's budget, and the spend that takes it past four fifths.
    purchase({ member: 49, other: 49 }, [{ item: "profile-pet" }]),
    purchase({ member: 60, other: 60 }, [{ item: "profile-pet" }]),
  ],
};
