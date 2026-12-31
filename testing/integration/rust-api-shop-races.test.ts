/**
 * Two requests at the same moment, for the coin and shop writes that Rust answers (docs/rust-api.md). Both to Node,
 * both to Rust, and one to each, which is what a deploy does: the answers and the rows, ledger included, must be the
 * same, and nothing is paid twice or goes below zero. Run with the servers of `machine.sh api`.
 */
import Redis from "ioredis";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { BASE_URL, closeDb, db, signUp } from "./lib/client";
import type { World } from "./rust-api/cases";
import { budget, money, purses } from "./rust-api/coins";
import { exchanges, plant as plantExchanges } from "./rust-api/exchanges";
import { gifting, plant as plantGifts } from "./rust-api/gifting";
import { plant as plantSelling } from "./rust-api/selling";

const NODE = process.env.RUST_API_NODE ?? "";
const PAIRS = [
  ["Node", "Node"],
  ["Rust", "Rust"],
  ["Node", "Rust"],
] as const;
const ROUNDS = 6;

const redis = process.env.REDIS_URL ? new Redis(process.env.REDIS_URL) : null;
const world = { ids: {}, seeded: {} } as World;
let cookie = "";
let address = 0;

beforeAll(async () => {
  if (!NODE) return;
  world.db = db();
  for (const name of ["member", "other", "admin", "banned"] as const) {
    const { client, id } = await signUp(`race-${name}`);
    world.ids[name] = id;
    if (name === "member")
      cookie = Object.entries(client.cookies)
        .map(([key, value]) => `${key}=${value}`)
        .join("; ");
  }
  Object.assign(world.seeded, await gifting.seed!(world));
  Object.assign(world.seeded, await exchanges.seed!(world));
}, 60_000);

afterAll(async () => {
  await redis?.quit();
  await closeDb();
});

interface Ask {
  method: string;
  path: string;
  body?: unknown;
  key?: string;
}

async function send(server: "Node" | "Rust", { method, path, body, key }: Ask) {
  address += 1;
  const res = await fetch((server === "Node" ? NODE : BASE_URL) + path, {
    method,
    body: body === undefined ? undefined : JSON.stringify(body),
    headers: {
      "x-forwarded-for": `198.19.${(address >> 8) & 255}.${address & 255}`,
      cookie,
      ...(body === undefined ? {} : { "content-type": "application/json" }),
      ...(key ? { "idempotency-key": key } : {}),
    },
  });
  expect((res.headers.get("server-timing") ?? "").startsWith("rust")).toBe(
    server === "Rust",
  );
  return {
    status: res.status,
    body: (await res.text())
      .replace(/\bc[0-9a-z]{24}\b/g, "<id>")
      .replace(/"until":"[^"]+"/, '"until":"…"'),
    replayed: res.headers.get("idempotency-replayed"),
  };
}

async function rowsOf(queries: { text: string; values?: unknown[] }[]) {
  const all = [];
  for (const query of queries)
    all.push((await world.db.query(query)).rows as Record<string, unknown>[]);
  return JSON.parse(
    JSON.stringify(all)
      .replace(/\bc[0-9a-z]{24}\b/g, "<id>")
      .replace(/\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z/g, "<time>"),
  ) as Record<string, unknown>[][];
}

/** Sends `asks` at once, `ROUNDS` times for each pair of servers, each time from the same start. */
async function race(
  before: () => Promise<unknown>,
  asks: [Ask, Ask],
  rows: { text: string; values?: unknown[] }[],
  check: (statuses: number[], rows: Record<string, unknown>[][]) => void,
  same = true,
) {
  const seen = new Set<string>();
  for (const pair of PAIRS)
    for (let round = 0; round < ROUNDS; round += 1) {
      await before();
      if (redis)
        for (const key of await redis.keys("rl:*:u:*")) await redis.del(key);
      const answers = await Promise.all([
        send(pair[0], asks[0]),
        send(pair[1], asks[1]),
      ]);
      const left = await rowsOf(rows);
      const statuses = answers.map((one) => one.status).sort();
      try {
        check(statuses, left);
      } catch (error) {
        console.error(pair, round, answers, JSON.stringify(left));
        throw error;
      }
      if (same)
        seen.add(
          JSON.stringify([
            answers.map((one) => `${one.status} ${one.body}`).sort(),
            left,
          ]),
        );
    }
  if (same) expect([...seen]).toHaveLength(1);
}

const coinsOf = (rows: Record<string, unknown>[][]) =>
  Number(rows[0]!.find((row) => row.userId === world.ids.member)?.coins);
const twice = (ask: Ask): [Ask, Ask] => [ask, ask];
const gift = (name: string) => `${world.ids.member}-sg-${name}`;
const sending = (more: Partial<Ask> = {}, itemId = "color.sunset"): Ask => ({
  method: "POST",
  path: "/api/gifts/scheduled",
  body: {
    recipient: world.seeded.giftTo,
    itemId,
    deliverAt: new Date(Date.now() + 864_000_000).toISOString().slice(0, 10) + "T00:00:00Z",
  },
  ...more,
});
const giftRows = () => [
  ...money(world, "sgift"),
  {
    text: `select "itemId", price, status from scheduled_gift where "senderId" = $1 order by "deliverAt", "itemId", status`,
    values: [world.ids.member],
  },
];
/** The gifts planted before, plus `coins` in the purse and no spending from elsewhere. */
const rich = async (coins: string, cap?: number) => {
  await plantGifts(world);
  await budget(world, cap === undefined ? {} : { member: cap });
  await purses(world, [["member", coins]]);
};
describe.skipIf(!NODE)("two requests at once", () => {
  it("tops up once", async () => {
    await race(
      async () => {
        await purses(world, [["member", "3"]]);
        await world.db.query(
          `delete from coin_transaction where "entityType" = 'daily-claim' and "recipientId" = $1`,
          [world.ids.member],
        );
      },
      twice({ method: "POST", path: "/api/coins/claim" }),
      money(world, "daily-claim"),
      (statuses, rows) => {
        expect(statuses).toEqual([200, 400]);
        expect([coinsOf(rows), rows[1]!.length]).toEqual([13, 1]);
      },
    );
  });

  it("sells the pet once", async () => {
    await race(
      async () => {
        await purses(world, [["member", "1000", false]]);
        await budget(world, {});
        await world.db.query(
          `delete from coin_transaction where "entityType" = 'profile-item' and "senderId" = $1`,
          [world.ids.member],
        );
      },
      twice({ method: "POST", path: "/api/coins/purchase", body: { item: "profile-pet" } }),
      money(world, "profile-item"),
      (statuses, rows) => {
        expect(statuses).toEqual([200, 409]);
        expect([coinsOf(rows), rows[1]!.length]).toEqual([950, 1]);
      },
    );
  });

  it("never takes a purse below zero with two gifts", async () => {
    await race(
      () => rich("100"),
      [sending(), sending({}, "color.ocean")],
      giftRows(),
      (statuses, rows) => {
        expect(statuses).toEqual([201, 400]);
        expect([coinsOf(rows), rows[1]!.length]).toEqual([0, 1]);
      },
      // Which of the two wins is chance.
      false,
    );
  });

  it("holds the month's budget against two spends", async () => {
    await race(
      () => rich("1000", 150),
      [sending(), sending({}, "color.ocean")],
      giftRows(),
      (statuses, rows) => {
        expect(statuses).toEqual([201, 403]);
        expect([coinsOf(rows), rows[1]!.length]).toEqual([900, 1]);
      },
      false,
    );
  });

  it("pays once for one retry key", async () => {
    let n = 0;
    const key = `race-${Date.now()}`;
    let now = key;
    await race(
      async () => {
        await rich("1000");
        now = `${key}-${(n += 1)}`;
      },
      // The key is read when each is sent.
      [sending({ get key() { return now; } }), sending({ get key() { return now; } })],
      giftRows(),
      (statuses, rows) => {
        expect([[201, 201], [201, 409]]).toContainEqual(statuses);
        expect([coinsOf(rows), rows[1]!.length]).toEqual([900, 1]);
      },
      false,
    );
  });

  it("gives the first answer again to a retry at either server", async () => {
    for (const [first, second] of [
      ["Node", "Rust"],
      ["Rust", "Node"],
      ["Rust", "Rust"],
    ] as const) {
      await rich("1000");
      const ask = sending({ key: "retry-1" });
      const one = await send(first, ask);
      const two = await send(second, ask);
      expect([one.status, two.status, two.replayed, two.body]).toEqual([
        201,
        201,
        "true",
        one.body,
      ]);
      const other = await send(second, { ...sending({}, "color.ocean"), key: "retry-1" });
      expect(other.status).toBe(409);
      expect(coinsOf(await rowsOf(giftRows()))).toBe(900);
    }
  });

  it("refunds a cancelled gift once", async () => {
    await race(
      () => rich("10"),
      twice({ method: "DELETE", path: `/api/gifts/scheduled/${gift("waiting")}` }),
      giftRows(),
      (statuses, rows) => {
        expect(statuses).toEqual([200, 409]);
        // The gift's price is a hundred and two.
        expect([coinsOf(rows), rows[1]!.length]).toEqual([112, 1]);
      },
    );
  });

  it("opens, joins, cancels and wishes once", async () => {
    await race(
      () => rich("10"),
      twice({ method: "POST", path: `/api/gifts/scheduled/${gift("new")}/unwrap` }),
      giftRows(),
      (statuses) => expect(statuses).toEqual([200, 200]),
    );
    const exchange = `${world.ids.member}-ex-tape`;
    await race(
      async () => {
        await plantExchanges(world);
        await world.db.query(
          `delete from gift_exchange_member where "exchangeId" = $1 and "userId" = $2`,
          [exchange, world.ids.member],
        );
      },
      twice({ method: "POST", path: `/api/gift-exchanges/${exchange}/join` }),
      [
        {
          text: `select "userId" from gift_exchange_member where "exchangeId" = $1 order by 1`,
          values: [exchange],
        },
      ],
      (statuses, rows) => {
        expect(statuses).toEqual([200, 200]);
        expect(rows[0]).toHaveLength(2);
      },
    );
    await race(
      () => plantSelling(world),
      twice({ method: "DELETE", path: `/api/market/listings/${world.ids.member}-sl-held` }),
      [
        {
          text: `select status::text from listing where id = $1`,
          values: [`${world.ids.member}-sl-held`],
        },
      ],
      (statuses) => expect(statuses).toEqual([200, 409]),
    );
    await race(
      () => plantSelling(world),
      twice({
        method: "POST",
        path: "/api/wishlist",
        body: { entityType: "shop_item", entityId: "sl-new", targetPrice: 7 },
      }),
      [
        {
          text: `select "entityId", "targetPrice" from wishlist_entry where "userId" = $1 and "entityId" = 'sl-new'`,
          values: [world.ids.member],
        },
      ],
      (statuses, rows) => {
        expect(statuses).toEqual([200, 200]);
        expect(rows[0]).toHaveLength(1);
      },
    );
  }, 60_000);
});
