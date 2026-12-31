/**
 * Two requests at the same moment, for the vault and the prediction market that Rust answers (docs/rust-api.md). Both
 * to Node, both to Rust, and one to each, which is what a deploy does: nothing is paid twice, nothing goes below zero,
 * and where the order of the two cannot matter the answers and the rows, ledger included, are the same for all three.
 * Run with the servers of `machine.sh api`.
 */
import Redis from "ioredis";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { BASE_URL, closeDb, db, signUp } from "./lib/client";

const NODE = process.env.RUST_API_NODE ?? "";
type Server = "Node" | "Rust";
const PAIRS: [Server, Server][] = [
  ["Node", "Node"],
  ["Rust", "Rust"],
  ["Node", "Rust"],
  ["Rust", "Node"],
];
const ROUNDS = 8;

const redis = process.env.REDIS_URL ? new Redis(process.env.REDIS_URL) : null;
let member = "";
let cookie = "";
let address = 0;
const market = (name: string) => `${member}-race-${name}`;

beforeAll(async () => {
  if (!NODE) return;
  const { client, id } = await signUp("race-stake");
  member = id;
  cookie = Object.entries(client.cookies)
    .map(([key, value]) => `${key}=${value}`)
    .join("; ");
  for (const name of ["a", "b"])
    await db().query(
      `insert into prediction (id, title, status, "updatedAt") values ($1, 'Race', 'OPEN', now())`,
      [market(name)],
    );
}, 60_000);

afterAll(async () => {
  await redis?.quit();
  await closeDb();
});

interface Ask {
  path: string;
  body: unknown;
}

async function send(server: Server, { path, body }: Ask) {
  address += 1;
  const res = await fetch((server === "Node" ? NODE : BASE_URL) + path, {
    method: "POST",
    body: JSON.stringify(body),
    headers: {
      "x-forwarded-for": `198.19.${(address >> 8) & 255}.${address & 255}`,
      "content-type": "application/json",
      cookie,
    },
  });
  expect((res.headers.get("server-timing") ?? "").startsWith("rust")).toBe(
    server === "Rust",
  );
  return { status: res.status, body: await res.text() };
}

/** A purse, a vault of a month ago, the two markets as new, and a holding in the first. */
async function start(coins: number, staked = 0, held = 0, cap?: number) {
  const q = (text: string, values: unknown[]) => db().query(text, values);
  const markets = [market("a"), market("b")];
  await q(
    `delete from coin_transaction where "senderId" = $1 or "recipientId" = $1`,
    [member],
  );
  await q(`delete from prediction_position where "userId" = $1`, [member]);
  await q(`delete from coin_stake where "userId" = $1`, [member]);
  await q(`delete from user_play_limits where "userId" = $1`, [member]);
  if (cap !== undefined)
    await q(
      `insert into user_play_limits ("userId", "dailyCoinCap", "updatedAt") values ($1, $2, now())`,
      [member, cap],
    );
  await q(
    `update prediction set "qYes" = $2, "qNo" = 0, volume = 0 where id = any($1)`,
    [markets, held],
  );
  await q(
    `insert into user_profile (id, "userId", coins, "updatedAt") values ($1, $1, $2, now()) on conflict ("userId") do update set coins = excluded.coins`,
    [member, coins],
  );
  if (staked)
    await q(
      `insert into coin_stake (id, "userId", principal, "lastAccrued", "updatedAt") values ($1, $1, $2, now() - interval '30 days', now())`,
      [member, staked],
    );
  if (held)
    await q(
      `insert into prediction_position (id, "predictionId", "userId", "yesShares", spent, "updatedAt") values ($1, $2, $3, $4, 100, now())`,
      [`${member}-held`, market("a"), member, held],
    );
}

interface Left {
  coins: number;
  stake: number;
  ledger: { amount: number; out: boolean; type: string }[];
  positions: { yesShares: number; spent: number; received: number }[];
  markets: { qYes: number; volume: number }[];
}

async function left(): Promise<Left> {
  const q = async (text: string) => (await db().query(text, [member])).rows;
  const [purse] = await q(
    `select coins from user_profile where "userId" = $1`,
  );
  const [vault] = await q(
    `select principal from coin_stake where "userId" = $1`,
  );
  return {
    coins: Number(purse?.coins),
    stake: Number(vault?.principal ?? 0),
    ledger: (
      await q(
        `select amount, "senderId" is not null as out, type::text from coin_transaction where "senderId" = $1 or "recipientId" = $1 order by 2, 1, 3`,
      )
    ).map((row) => ({ ...row, amount: Number(row.amount) })),
    positions: await q(
      `select "yesShares", spent, received from prediction_position where "userId" = $1 order by "predictionId"`,
    ),
    markets: await q(
      `select "qYes", volume from prediction where id like $1 || '-race-%' order by id`,
    ),
  };
}

/** Sends the two at once, `ROUNDS` times for each pair of servers, each time from the same start. */
async function race(
  before: () => Promise<unknown>,
  asks: () => [Ask, Ask],
  check: (statuses: number[], rows: Left, bodies: string[]) => void,
  same = true,
) {
  const seen = new Set<string>();
  for (const pair of PAIRS)
    for (let round = 0; round < ROUNDS; round += 1) {
      await before();
      if (redis)
        for (const key of await redis.keys("rl:*:u:*")) await redis.del(key);
      const [first, second] = asks();
      const answers = await Promise.all([
        send(pair[0], first),
        send(pair[1], second),
      ]);
      const rows = await left();
      const bodies = answers.map((one) => `${one.status} ${one.body}`).sort();
      try {
        check(answers.map((one) => one.status).sort(), rows, bodies);
      } catch (error) {
        console.error(pair, round, bodies, JSON.stringify(rows));
        throw error;
      }
      seen.add(JSON.stringify([bodies, rows]));
    }
  if (same) expect([...seen]).toHaveLength(1);
}

const twice = (ask: Ask) => (): [Ask, Ask] => [ask, ask];
const deposit = (amount: number): Ask => ({
  path: "/api/staking/deposit",
  body: { amount },
});
const withdraw = (amount: number): Ask => ({
  path: "/api/staking/withdraw",
  body: { amount },
});
const buy = (name: string, amount: number): Ask => ({
  path: `/api/predictions/${market(name)}/trade`,
  body: { side: "YES", amount },
});
const sell = (shares: number, key: string): Ask => ({
  path: `/api/predictions/${market("a")}/sell`,
  body: { side: "YES", shares, minProceeds: 0, key },
});

describe.skipIf(!NODE)("two requests at once", () => {
  it("empties a vault once", async () => {
    await race(
      () => start(0, 1_000_000),
      twice(withdraw(1_000_000)),
      (statuses, rows) => {
        expect(statuses).toEqual([200, 400]);
        expect([rows.coins, rows.stake, rows.ledger.length]).toEqual([
          1_009_863, 0, 1,
        ]);
      },
    );
  }, 60_000);

  it("pays the interest of a vault once", async () => {
    await race(
      () => start(0, 1_000_000),
      twice(withdraw(0)),
      (statuses, rows) => {
        expect(statuses).toEqual([200, 200]);
        expect([rows.coins, rows.stake, rows.ledger.length]).toEqual([
          9863, 1_000_000, 1,
        ]);
      },
    );
  }, 60_000);

  it("stakes the same coins once", async () => {
    await race(
      () => start(500),
      twice(deposit(500)),
      (statuses, rows) => {
        expect(statuses).toEqual([200, 400]);
        expect([rows.coins, rows.stake, rows.ledger.length]).toEqual([
          0, 500, 1,
        ]);
      },
    );
  }, 60_000);

  it("adds two first deposits up", async () => {
    await race(
      () => start(500),
      twice(deposit(200)),
      (statuses, rows) => {
        expect(statuses).toEqual([200, 200]);
        expect([rows.coins, rows.stake, rows.ledger.length]).toEqual([
          100, 400, 2,
        ]);
      },
    );
  }, 60_000);

  it("never stakes on a market with coins that are gone", async () => {
    await race(
      () => start(100),
      twice(buy("a", 100)),
      (statuses, rows) => {
        expect(statuses).toEqual([200, 400]);
        expect([rows.coins, rows.ledger.length, rows.markets[0]!.volume]).toEqual(
          [0, 1, 100],
        );
      },
    );
    // Two markets, so no lock of a market is between them.
    await race(
      () => start(100),
      () => [buy("a", 100), buy("b", 100)],
      (statuses, rows) => {
        expect(statuses).toEqual([200, 400]);
        expect([rows.coins, rows.ledger.length, rows.positions.length]).toEqual([
          0, 1, 1,
        ]);
      },
      false,
    );
  }, 120_000);

  it("prices the second of two trades after the first", async () => {
    await race(
      () => start(1000),
      twice(buy("a", 100)),
      (statuses, rows) => {
        expect(statuses).toEqual([200, 200]);
        expect([rows.coins, rows.ledger.length, rows.markets[0]!.volume]).toEqual(
          [800, 2, 200],
        );
        expect(rows.positions[0]!.yesShares).toBe(rows.markets[0]!.qYes);
      },
    );
  }, 60_000);

  it("holds the day's limit against two stakes on one market", async () => {
    await race(
      () => start(1000, 0, 0, 150),
      twice(buy("a", 100)),
      (statuses, rows) => {
        expect(statuses).toEqual([200, 403]);
        expect([rows.coins, rows.ledger.length]).toEqual([900, 1]);
      },
    );
  }, 60_000);

  it("sells a holding once", async () => {
    await race(
      () => start(0, 0, 150.5),
      () => [sell(150.5, "first-key"), sell(150.5, "other-key")],
      (statuses, rows) => {
        expect(statuses).toEqual([200, 409]);
        expect([rows.ledger.length, rows.positions[0]!.yesShares]).toEqual([
          1, 0,
        ]);
        expect(rows.coins).toBe(rows.ledger[0]!.amount);
        expect(rows.markets[0]!.qYes).toBe(0);
      },
    );
  }, 60_000);

  it("sells once under one key", async () => {
    await race(
      () => start(0, 0, 150.5),
      twice(sell(50, "same-key-1")),
      (statuses, rows, bodies) => {
        expect(statuses).toEqual([200, 200]);
        expect([rows.ledger.length, rows.positions[0]!.yesShares]).toEqual([
          1, 100.5,
        ]);
        expect(rows.coins).toBe(rows.ledger[0]!.amount);
        expect(bodies.filter((body) => body.includes('"replayed":true'))).toHaveLength(
          1,
        );
      },
    );
  }, 60_000);
});
