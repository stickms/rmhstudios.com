import Redis from "ioredis";
import type pg from "pg";
import type { Case, Domain, Ids, World } from "./cases";
import { insert } from "./insert";

const readers = (ids: Ids) => [ids.member, ids.other, ids.admin, ids.banned];
/** The markets that money moves on, apart from the ones that are only talked about. */
const bet = ({ ids }: { ids: Ids }, name: string) => `${ids.member}-bet-${name}`;
const BETS = ["open", "skew", "shut", "later", "done", "waiting"];
const bets = (world: World) => BETS.map((name) => bet(world, name));
const ACCOUNTS = (db: pg.Pool, ids: Ids, coins: string[]) =>
  db.query(
    `insert into user_profile (id, "userId", coins, "updatedAt") select i, i, c, now() from unnest($1::text[], $2::bigint[]) t(i, c) on conflict ("userId") do update set coins = excluded.coins`,
    [readers(ids).slice(0, coins.length), coins],
  );

/** The markets as they are before a trade: nobody's ledger, positions or limits but these. */
async function table(world: World) {
  const { db, ids } = world;
  const at = bets(world);
  await db.query(
    `delete from coin_transaction where "entityType" = 'prediction' and "entityId" = any($1)`,
    [at],
  );
  await db.query(
    `delete from prediction_position where "predictionId" = any($1)`,
    [at],
  );
  await db.query(`delete from user_play_limits where "userId" = any($1)`, [
    readers(ids),
  ]);
  await db.query(
    `delete from admin_audit_log where "targetId" = any($1) and action = 'account.recovery.completed'`,
    [readers(ids)],
  );
  await db.query(
    `update prediction set "qYes" = case when id = $2 then 900.25 else 0 end, "qNo" = case when id = $2 then 13.5 else 0 end,
       volume = 0, status = case when id = $3 then 'RESOLVED_NO' when id = $4 then 'PENDING' else 'OPEN' end::"PredictionStatus"
     where id = any($1)`,
    [at, bet(world, "skew"), bet(world, "done"), bet(world, "waiting")],
  );
  await ACCOUNTS(db, ids, ["1000000", "150", "1000"]);
}

const moved: NonNullable<Case["rows"]> = (world) => [
  {
    text: `select id, "qYes", "qNo", volume, status from prediction where id = any($1) order by 1`,
    values: [bets(world)],
  },
  {
    text: `select "predictionId", "userId", "yesShares", "noShares", spent, received, settled, "lastP" from prediction_position where "predictionId" = any($1) order by 1, 2`,
    values: [bets(world)],
  },
  {
    text: `select "userId", coins from user_profile where "userId" = any($1) order by 1`,
    values: [readers(world.ids)],
  },
  {
    text: `select "senderId", "recipientId", amount, type, note, "entityType", "entityId", "idempotencyKey" from coin_transaction where "entityType" = 'prediction' and "entityId" = any($1) order by 1, 2, 3, 8`,
    values: [bets(world)],
  },
];

const tradePaths: Case["paths"] = (world) =>
  [...BETS, "none"].map(
    (name) => `/api/predictions/${bet(world, name)}/trade`,
  );
const onOpen = (end: string): Case["paths"] => (world) => [
  `/api/predictions/${bet(world, "open")}/${end}`,
];

const trades = [
  // The market's own size, whose exponential V8 answers by name.
  { side: "YES", amount: 120 },
  { side: "NO", amount: 120 },
  { side: "YES", amount: 100 },
  { side: "NO", amount: 1 },
  { side: "YES", amount: 151 },
  { side: "NO", amount: 100000 },
  { side: "YES", amount: 100, minShares: 1 },
  { side: "YES", amount: 100, minShares: 100000 },
  { side: "YES", amount: 100001 },
  { side: "YES", amount: 0 },
  { side: "YES", amount: -1 },
  { side: "YES", amount: 1.5 },
  { side: "YES", amount: "1" },
  { side: "YES", amount: null },
  { side: "YES" },
  { side: "MAYBE", amount: 1 },
  { amount: 1 },
  '{"side":"YES","amount":1e999}',
  '{"side":"YES","amount":-1e999}',
  { side: "YES", amount: 1e300 },
  { side: "YES", amount: -1e300 },
  { side: "YES", amount: 1, minShares: 0 },
  { side: "YES", amount: 1, minShares: null },
  { side: "YES", amount: 1, minShares: "2" },
  {},
  [],
  null,
  "x",
  "7",
];

/** Holdings to sell: `member` holds both sides, `other` a little, `admin` nothing. A sale under `spent-key-1` is made. */
async function held(world: World) {
  const { db, ids } = world;
  await table(world);
  await db.query(
    `update prediction set "qYes" = 310.7, "qNo" = 120.25, volume = 400 where id = $1`,
    [bet(world, "open")],
  );
  for (const [user, yes, no] of [
    [ids.member, 250.7, 120.25],
    [ids.other, 60, 0],
  ] as const)
    await db.query(
      `insert into prediction_position (id, "predictionId", "userId", "yesShares", "noShares", spent, "updatedAt")
       values ($1, $2, $3, $4, $5, 200, now())`,
      [`${user}-held`, bet(world, "open"), user, yes, no],
    );
  await db.query(
    `insert into coin_transaction (id, "recipientId", amount, type, "entityType", "entityId", "idempotencyKey")
     values ($1, $2, 7, 'WAGER', 'prediction', $3, $4)`,
    [
      `${ids.member}-sale`,
      ids.member,
      bet(world, "open"),
      `prediction-sale:${bet(world, "open")}:${ids.member}:spent-key-1`,
    ],
  );
}

const sale = (more: object) => ({
  side: "YES",
  shares: 10,
  minProceeds: 0,
  key: "a-new-key-1",
  ...more,
});
const sales = [
  sale({}),
  sale({ side: "NO", shares: 120.25 }),
  sale({ shares: 250.7 }),
  sale({ shares: 250.7000000001 }),
  sale({ shares: 250.71 }),
  sale({ shares: 0.001 }),
  sale({ minProceeds: 100 }),
  sale({ key: "spent-key-1" }),
  sale({ key: "short" }),
  sale({ key: "a".repeat(37) }),
  sale({ key: "not a key!" }),
  sale({ key: 5 }),
  sale({ shares: 0 }),
  sale({ shares: "3" }),
  sale({ minProceeds: -1 }),
  sale({ minProceeds: 0.5 }),
  sale({ side: "yes" }),
  { side: "YES", shares: 1 },
  { side: "YES", shares: 1, minProceeds: 0 },
  {},
  null,
];

/** What a member has asked to be refused, on the member who has the most to spend. */
const limited =
  (sql: string): NonNullable<Case["before"]> =>
  async (world) => {
    await table(world);
    await world.db.query(
      `insert into user_play_limits ("userId", "dailyCoinCap", "selfExcludedUntil", "coolOffUntil", "pendingCap", "pendingCapAt", "updatedAt")
       select $1, ${sql}, now()`,
      [world.ids.member],
    );
  };
const stakes = [
  { side: "YES", amount: 50 },
  { side: "YES", amount: 51 },
];
const LIMITS = [
  `50, null, null, null, null`,
  `null, '2099-01-01', '2099-01-01', null, null`,
  `null, null, '2099-01-01T12:34:56.789Z', null, null`,
  `50, '2000-01-01', '2000-01-01', 60, '2000-01-01'`,
  `50, null, null, null, '2000-01-01'`,
  `50, null, null, 60, '2099-01-01'`,
];

/** Node keeps a member's restrictions for half a minute, and nothing here tells it that they changed. */
async function unkept() {
  const redis = new Redis(process.env.REDIS_URL!);
  const keys = await redis.keys("*feature-restrictions*");
  if (keys.length) await redis.del(keys);
  await redis.publish(
    "cache:invalidate",
    JSON.stringify({ type: "prefix", prefix: "", origin: "test" }),
  );
  await new Promise((done) => setTimeout(done, 25));
  await redis.quit();
}

/** Two comments to take away, one of `member` and one of `other`, and no record of it. */
async function said(world: World) {
  const { db, ids } = world;
  const at = bet(world, "open");
  await db.query(
    `delete from admin_audit_log where action = 'prediction-comment.delete' and "targetId" like $1`,
    [`${ids.member}-gone-%`],
  );
  await db.query(`delete from prediction_comment where "predictionId" = any($1)`, [
    bets(world),
  ]);
  for (const [name, user] of [
    ["member", ids.member],
    ["other", ids.other],
    ["banned", ids.banned],
  ] as const)
    await db.query(
      `insert into prediction_comment (id, "predictionId", "userId", body) values ($1, $2, $3, 'hm')`,
      [`${ids.member}-gone-${name}`, at, user],
    );
}

export const predictions: Domain = {
  name: "predictions",
  async seed({ db, ids }) {
    const { member, other, admin, banned } = ids;
    const at = (name: string | number) => `${member}-market-${name}`;
    const names = [
      ["open", "OPEN", other],
      ["done", "RESOLVED_YES", other],
      ["waiting", "PENDING", member],
      ["refused", "DENIED", other],
      ["orphan", "PENDING", null],
      ["quiet", "OPEN", other],
    ] as const;
    await insert(
      db,
      "prediction",
      names.map(([name, status, creatorId]) => ({
        id: at(name),
        title: `Will ${name}?`,
        status,
        creatorId,
        updatedAt: "2026-01-01",
      })),
    );
    // By everybody: `banned` is banned and has blocked `member`, and `admin` muted `other` until yesterday.
    const past = at("was-banned");
    await insert(db, "user", [
      {
        id: past,
        name: null,
        email: `${past}@example.test`,
        updatedAt: "2026-01-01",
        bannedUntil: "2026-01-01",
      },
    ]);
    await db.query(
      `insert into user_mute (id, "muterId", "mutedId") values ($1, $2, $3) on conflict do nothing`,
      [at("mute"), other, admin],
    );
    const authors = [member, other, admin, banned, past];
    await insert(
      db,
      "prediction_comment",
      names.flatMap(([name], market) =>
        name === "quiet"
          ? []
          : Array.from({ length: market === 0 ? 70 : 3 }, (_, n) => ({
              id: at(`${name}-comment${String(n).padStart(2, "0")}`),
              predictionId: at(name),
              userId: authors[n % authors.length],
              body: `I say "${n}" <b> 👍`,
              side: [null, "YES", "NO"][n % 3],
              shares: n,
              // Four at one moment.
              createdAt: new Date(
                Date.UTC(2026, 0, 1, 0, Math.floor(n / 4), 0, 123),
              ).toISOString(),
            })),
      ),
    );
    await insert(
      db,
      "prediction",
      BETS.map((name) => ({
        id: `${member}-bet-${name}`,
        title: `Bet "${name}" 👍`,
        description: name === "open" ? "Said <here>" : null,
        creatorId: name === "skew" ? null : other,
        status: "OPEN",
        resolverKey: name === "skew" ? "build.likes" : null,
        subjectUrl: name === "skew" ? "/builds/x" : null,
        closesAt:
          name === "shut"
            ? "2026-01-01T00:00:00Z"
            : name === "later"
              ? "2099-01-01T00:00:00.250Z"
              : null,
        updatedAt: "2026-01-01",
      })),
    );
    // Ten that wait, so that `other` may submit no more.
    await insert(
      db,
      "prediction",
      Array.from({ length: 10 }, (_, n) => ({
        id: at(`pending${n}`),
        title: `Waiting ${n}`,
        creatorId: other,
        status: "PENDING",
        updatedAt: "2026-01-01",
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/predictions/$id",
      paths: (world) => [
        ...[...BETS, "none"].map((name) => `/api/predictions/${bet(world, name)}`),
        ...["waiting", "refused", "orphan"].map(
          (name) => `/api/predictions/${world.ids.member}-market-${name}`,
        ),
      ],
      before: held,
    },
    {
      endpoint: "POST /api/predictions/$id/trade",
      paths: tradePaths,
      bodies: [{ side: "YES", amount: 100 }, { side: "NO", amount: 7 }],
      before: table,
      rows: moved,
    },
    {
      endpoint: "POST /api/predictions/$id/trade",
      paths: (world) => [
        `/api/predictions/${bet(world, "open")}/trade`,
        `/api/predictions/${bet(world, "skew")}/trade`,
      ],
      bodies: trades,
      before: table,
      rows: moved,
    },
    {
      // On what is already held.
      endpoint: "POST /api/predictions/$id/trade",
      paths: onOpen("trade"),
      bodies: [{ side: "YES", amount: 33 }, { side: "NO", amount: 150 }],
      before: held,
      rows: moved,
    },
    ...LIMITS.map(
      (sql): Case => ({
        endpoint: "POST /api/predictions/$id/trade",
        paths: onOpen("trade"),
        bodies: stakes,
        before: limited(sql),
        rows: moved,
        readers: ["member"],
      }),
    ),
    {
      endpoint: "POST /api/predictions/$id/sell",
      paths: onOpen("sell"),
      bodies: sales,
      before: held,
      rows: moved,
    },
    {
      endpoint: "POST /api/predictions/$id/sell",
      paths: (world) =>
        [...BETS.slice(1), "none"].map(
          (name) => `/api/predictions/${bet(world, name)}/sell`,
        ),
      bodies: [sale({})],
      before: held,
      rows: moved,
    },
    {
      endpoint: "POST /api/predictions",
      paths: ["/api/predictions"],
      bodies: [
        { title: "Submitted by a case?" },
        { title: "  Submitted  with space  ", description: "  d  " },
        { title: "Submitted empty", description: "   " },
        { title: "Submitted later", closesAt: "2099-01-01T00:00:00.5Z" },
        { title: "Submitted null", closesAt: null },
        { title: "Submitted late", closesAt: "2020-01-01T00:00:00Z" },
        { title: "Submitted bad", closesAt: "2099-02-29T00:00:00Z" },
        { title: "Submitted bad", closesAt: "2099-01-01T00:00Z" },
        { title: "Submitted bad", closesAt: "2099-01-01T00:00:00+01:00" },
        { title: "Submitted bad", closesAt: 5 },
        { title: "Submitted bad", description: null },
        { title: "Submitted bad", description: "x".repeat(1001) },
        { title: "short" },
        { title: "x".repeat(161) },
        { title: 1 },
        {},
        [],
      ],
      before: async ({ db, ids }) => {
        await db.query(
          `delete from prediction where "creatorId" = any($1) and title like 'Submitted%'`,
          [readers(ids)],
        );
      },
      rows: ({ ids }) => [
        {
          text: `select title, description, "creatorId", status, "closesAt", b, "qYes", volume from prediction where "creatorId" = any($1) and title like 'Submitted%' order by 1, 2, 3`,
          values: [readers(ids)],
        },
      ],
    },
    {
      endpoint: "POST /api/predictions/$id/comments",
      paths: (world) =>
        ["open", "done", "waiting", "none"].map(
          (name) => `/api/predictions/${bet(world, name)}/comments`,
        ),
      bodies: [
        { body: "  I say <so> 👍  " },
        { body: "x".repeat(501) },
        { body: "   " },
        { body: 1 },
        {},
      ],
      before: async (world) => {
        await held(world);
        await world.db.query(
          `delete from prediction_comment where "predictionId" = any($1)`,
          [bets(world)],
        );
        await world.db.query(
          `delete from feature_restriction where "userId" = $1`,
          [world.ids.admin],
        );
      },
      rows: (world) => [
        {
          text: `select "predictionId", "userId", body, side, shares from prediction_comment where "predictionId" = any($1) order by 1, 2`,
          values: [bets(world)],
        },
      ],
    },
    ...["'2099-01-01T00:00:00Z'", "null"].map(
      (until): Case => ({
        endpoint: "POST /api/predictions/$id/comments",
        paths: onOpen("comments"),
        bodies: [{ body: "may I" }],
        readers: ["member"],
        before: async ({ db, ids }) => {
          await db.query(
            `delete from feature_restriction where "userId" = $1`,
            [ids.member],
          );
          await db.query(
            `insert into feature_restriction (id, "userId", feature, reason, "expiresAt") values ($1, $2, 'comment', 'r', ${until})`,
            [`${ids.member}-restriction`, ids.member],
          );
          await unkept();
        },
      }),
    ),
    {
      endpoint: "DELETE /api/predictions/comments/$id",
      paths: ({ ids }) =>
        ["member", "other", "banned", "none"].map(
          (name) => `/api/predictions/comments/${ids.member}-gone-${name}`,
        ),
      before: async (world) => {
        // The restriction of the cases above is over.
        await world.db.query(
          `delete from feature_restriction where "userId" = $1`,
          [world.ids.member],
        );
        await unkept();
        await said(world);
      },
      rows: (world) => [
        {
          text: `select id from prediction_comment where "predictionId" = any($1) order by 1`,
          values: [bets(world)],
        },
        {
          text: `select "adminId", action, "targetType", "targetId", detail from admin_audit_log where "targetId" like $1 order by 4`,
          values: [`${world.ids.member}-gone-%`],
        },
      ],
    },
    {
      endpoint: "GET /api/predictions/$id/comments",
      paths: ({ ids }) => {
        const at = (name: string) => `${ids.member}-market-${name}`;
        const minute = (n: number) => Date.UTC(2026, 0, 1, 0, n, 0, 123);
        const open = `/api/predictions/${at("open")}/comments`;
        return [
          open,
          `${open}?cursor=${minute(12)}.${at("open-comment50")}`.slice(0, 400),
          `${open}?cursor=${minute(12)}.${at("open-comment48")}`,
          `${open}?cursor=${minute(3)}.zzz`,
          `${open}?cursor=${minute(3)}.!`,
          `${open}?cursor=0.x`,
          `${open}?cursor=-0.x`,
          `${open}?cursor=1e15.x`,
          `${open}?cursor=0x19b7f8f0000.x`,
          `${open}?cursor=8640000000000000.x`,
          `${open}?cursor=8640000000000001.x`,
          `${open}?cursor=253402300800000.x`,
          `${open}?cursor=x.y`,
          `${open}?cursor=.y`,
          `${open}?cursor=5.`,
          `${open}?cursor=`,
          `${open}?cursor=a&cursor=0.x`,
          `${open}?cursor=${"9".repeat(80)}`,
          `${open}?cursor=${"9".repeat(81)}`,
          ...["done", "waiting", "refused", "orphan", "quiet", "none"].map(
            (name) => `/api/predictions/${at(name)}/comments`,
          ),
        ];
      },
    },
  ],
};
