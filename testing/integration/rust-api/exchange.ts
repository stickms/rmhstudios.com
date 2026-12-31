/**
 * `/api/v1/exchange/*` and the trade-share preview, against a stand-in for rmx-server. Node and Rust must both be
 * started with `RMX_URL` and `RMX_INTERNAL_SECRET`, and this file listens at that address. What the stand-in is asked
 * comes back in the text fields of its answers, so what each server forwards is compared too.
 */
import { createHash } from "node:crypto";
import { createServer, type IncomingMessage } from "node:http";
import Redis from "ioredis";
import type { Case, Domain, World } from "./cases";
import { forgetSpent, keyOf, presented } from "./developer-read";
import { insert } from "./insert";

let world: World;
const DAY = 86_400_000;
/** Fixed for a run, so both servers price the same trade. */
const then = Math.floor(Date.now() / 1000) * 1000 - 3_600_000;

type Answer = [number, unknown, Record<string, string>?];
const refused = (code: string, message?: string): Answer => [
  422,
  { error: { code, message } },
];

const season = {
  id: "7",
  startsAt: 1,
  endsAt: "2027-01-01T00:00:00Z",
  secret: "x",
};
const order = (said: string, more: object = {}) => ({
  hidden: true,
  updatedAt: 2,
  id: 42,
  clientOrderId: said,
  symbol: "PEAR",
  side: "buy",
  type: "limit",
  price: null,
  qty: "1",
  tif: "gtc",
  status: "open",
  ...more,
});

function fill(
  id: number,
  orderId: number,
  side: string,
  px: string,
  qty: string,
  ts: number | string,
) {
  return {
    id,
    orderId,
    symbol: "X",
    side,
    px,
    qty,
    fee: "0.07",
    liquidity: "taker",
    ts,
    extra: 1,
  };
}

function fillsOf(symbol: string, before: string | null): unknown[] {
  if (symbol === "HODL")
    return Array.from({ length: 500 }, (_, i) =>
      fill(i + 1, 1, "buy", "1", "1", then),
    );
  if (symbol === "JNJS" && !before)
    return Array.from({ length: 500 }, (_, i) =>
      fill(10_000 - i, 9, "buy", "1.00", "1", then - 10 * DAY),
    );
  if (symbol === "JNJS") return [fill(1, 77, "sell", "2.00", "3", then)];
  if (symbol === "RMHC")
    return [
      fill(3, 100, "sell", "12.3456", "0.50009", then),
      fill(
        1,
        90,
        "buy",
        "10",
        "0.3333",
        new Date(then - 3 * DAY).toISOString(),
      ),
      fill(2, 91, "buy", "11.01", "0.9999", then - 3 * DAY + 5),
    ];
  if (symbol === "GSAX")
    return [
      fill(1, 90, "buy", "10", "1", then),
      fill(2, 100, "sell", "9", "2", then + 5),
    ];
  if (symbol === "BETA") return [];
  return [
    fill(4, 101, "sell", "9.99", "2", then + 60_000),
    fill(1, 90, "buy", "10.00", "3", then - 1_800_000),
    fill(3, 100, "sell", "10.50", "2", then),
    fill(2, 91, "buy", "10.10", "4", then - 1_800_000),
  ];
}

async function answer(req: IncomingMessage, body: string): Promise<Answer> {
  const url = new URL(req.url!, "http://engine");
  const account = String(req.headers["x-rmx-account"] ?? "");
  if (req.headers["x-rmx-internal"] !== process.env.RMX_INTERNAL_SECRET)
    return [401, { error: { code: "forbidden" } }];
  const said = `${req.method} ${url.pathname}${url.search} as ${account} ${req.headers["content-type"] ?? ""} ${body}`;
  const sym = url.pathname.split("/")[3] ?? "";
  const odd = url.searchParams.get("symbol") ?? sym;
  if (odd === "DOWN") return [500, {}];
  if (odd === "BAD") return [200, { nothing: true }];
  if (odd === "TEXT") return [200, "not json"];
  if (odd === "EMPTY") return [204, ""];
  if (odd === "MOVED") return [302, "", { location: "http://127.0.0.1:1/" }];
  if (odd === "SLOW") await new Promise((done) => setTimeout(done, 3000));
  if (odd === "NO") return refused("insufficient_funds", "Not enough cash.");
  if (odd === "BARE") return refused("market_closed");
  if (odd === "WEIRD") return [409, { error: { code: "Bad Code" } }];
  if (odd === "LONG")
    return [404, { error: { code: "not_found", message: "x".repeat(501) } }];

  const path = url.pathname;
  if (path === "/v1/markets")
    return [
      200,
      [
        {
          symbol: "PEAR",
          name: said,
          kind: "stock",
          sector: "tech",
          tickSize: "0.01",
          qtyDecimals: 0,
          status: "open",
          nextChange: null,
          bot: 1,
        },
      ],
    ];
  if (path.endsWith("/ticker")) {
    const none = sym === "CHIL";
    const noBid = sym === "TSLO" || none;
    return [
      200,
      {
        symbol: sym,
        last: none ? null : "11.25",
        bid: noBid ? null : "11.00",
        ask: "11.03",
        bidSize: null,
        askSize: "1",
        sessionOpen: true,
        high: null,
        low: null,
        volume: "3",
        change: "-1.5",
        changePct: null,
        ts: 5,
      },
    ];
  }
  if (path.endsWith("/book"))
    return [
      200,
      { seq: "12", ts: said, bids: [["1.00", "2"]], asks: [], owners: [] },
    ];
  if (path.endsWith("/trades"))
    return [
      200,
      [
        {
          id: "18446744073709551615",
          px: "1",
          qty: "2",
          aggressor: "sell",
          ts: said,
          taker: "x",
        },
      ],
    ];
  if (path.endsWith("/candles")) {
    if (sym === "WALL") return refused("unknown_symbol");
    const many = sym === "ABIT" ? 400 : 3;
    const v = String(url.searchParams.get("interval")?.length ?? 0);
    return [
      200,
      Array.from({ length: many }, (_, i) => ({
        t: i % 2 ? then - i * 1000 : new Date(then - i * 1000).toISOString(),
        o: "1",
        h: "2",
        l: "0.5",
        c: `10.${String(i % 100).padStart(2, "0")}`,
        v,
      })),
    ];
  }
  if (path === "/v1/news")
    return [
      200,
      [{ id: 3, ts: 4, symbols: ["PEAR"], headline: said, source: "bot" }],
    ];
  if (path === "/v1/seasons/current") return [200, season];
  if (path === "/v1/firms")
    return [
      200,
      [
        {
          id: "f",
          name: said,
          instruments: [],
          equity: "1",
          pnlDay: "-2",
          pnlSeason: "3.5",
          volume: "4",
          marketSharePct: "5",
          avgSpreadBp: "6",
          asOf: 7,
          position: "9",
        },
      ],
    ];
  if (path === "/v1/account") {
    if (account === world.ids.admin) return refused("not_found", "No account.");
    return [
      200,
      {
        cash: "100.00",
        reserved: "0",
        equity: "100",
        season,
        feeTier: 1,
        volume30d: "0",
        nextTierAt: null,
        userId: account,
        marginStatus: "ok",
        lastBuyIn: null,
        positions: [
          {
            symbol: "PEAR",
            qty: "1",
            avgPx: "2",
            last: null,
            unrealizedPnl: "0",
            side: "long",
            botState: 1,
          },
        ],
      },
    ];
  }
  if (path === "/v1/orders" && req.method === "GET")
    return [200, [order(said)]];
  if (path === "/v1/orders" && req.method === "DELETE")
    return [200, { cancelled: said.length, who: account }];
  if (path === "/v1/orders") {
    const asked = JSON.parse(body) as {
      symbol: string;
      clientOrderId?: string;
    };
    if (asked.symbol === "NOCASH")
      return refused("insufficient_funds", "Not enough cash.");
    if (asked.symbol === "AWAY") return [503, {}];
    return [201, order(said, { postOnly: false })];
  }
  if (path.startsWith("/v1/orders/")) {
    if (sym === "404")
      return [404, { error: { code: "not_found", message: "No such order." } }];
    return [200, order(said, { id: sym, status: "cancelled" })];
  }
  if (path === "/v1/fills") {
    if (account === world.ids.other && odd === "NVY")
      return refused("not_found");
    if (url.searchParams.get("limit") === "500")
      return [200, fillsOf(odd, url.searchParams.get("before"))];
    return [200, [fill(1, 2, "buy", "1", "2", said)]];
  }
  if (path === "/v1/leaderboard")
    return [
      200,
      [world.ids.other, "nobody-there", world.ids.banned, world.ids.member].map(
        (userId, i) => ({
          rank: i + 1,
          userId,
          returnPct: i % 2 ? "-3.50" : 1.5 + i,
          equity: "100",
          season: url.search,
        }),
      ),
    ];
  return [404, { error: { code: "not_found" } }];
}

function listen() {
  if (!process.env.RMX_URL) return;
  const server = createServer((req, res) => {
    let body = "";
    req.setEncoding("utf8");
    req.on("data", (chunk) => (body += chunk));
    req.on("end", async () => {
      const [status, value, headers] = await answer(req, body);
      res.writeHead(status, { "content-type": "application/json", ...headers });
      res.end(typeof value === "string" ? value : JSON.stringify(value));
    });
  });
  server.listen(Number(new URL(process.env.RMX_URL).port), "127.0.0.1");
  server.unref();
}

async function forget() {
  await forgetSpent();
  if (!process.env.REDIS_URL) return;
  const redis = new Redis(process.env.REDIS_URL);
  const keys = await redis.keys("rl:exchange-*");
  if (keys.length) await redis.del(keys);
  await redis.quit();
}

const trader = (w: World) => `${keyOf(w, "trader")}`;
/** The session, the trading key, and a key that only reads. */
const few = (w: World): Record<string, string>[] => [
  {},
  { authorization: `Bearer ${trader(w)}` },
  { authorization: `Bearer ${keyOf(w, "read")}` },
];

/** A read: the plain address with every kind of key, and every address by every reader. */
function reads(path: string, more: string[]): Case[] {
  const endpoint = `GET ${path.replace("/PEAR/", "/$sym/").replace("/RMH20/", "/$sym/").replace(/\?.*/, "")}`;
  return [
    {
      endpoint,
      paths: [path],
      headers: (w) => [
        {},
        ...presented(w),
        { authorization: `Bearer ${trader(w)}` },
      ],
      readers: ["nobody", "member"],
      before: forget,
      unstable: ["request_id"],
    },
    {
      endpoint,
      paths: [path, ...more],
      before: forget,
      unstable: ["request_id"],
    },
    {
      endpoint,
      paths: [path, ...more],
      headers: few,
      readers: ["nobody"],
      before: forget,
      unstable: ["request_id"],
    },
  ];
}

const q = (path: string, ...queries: string[]) =>
  queries.map((query) => `${path}?${query}`);
const ODD = [
  "DOWN",
  "BAD",
  "TEXT",
  "EMPTY",
  "MOVED",
  "NO",
  "BARE",
  "WEIRD",
  "LONG",
];
const M = "/api/v1/exchange/markets";

const good = {
  symbol: "PEAR",
  side: "buy",
  type: "limit",
  qty: "1.5",
  price: "2",
  tif: "gtc",
};
const bodies: unknown[] = [
  good,
  {
    ...good,
    account: "someone-else",
    userId: "x",
    postOnly: true,
    clientOrderId: "a.b:c-d_1",
  },
  { tif: "ioc", qty: "1", type: "market", side: "sell", symbol: "RMHC" },
  { ...good, symbol: "NOCASH" },
  { ...good, symbol: "AWAY" },
  "",
  "nonsense",
  null,
  [],
  "5",
  {},
  { ...good, symbol: 5 },
  { ...good, symbol: "toolongsym" },
  { ...good, side: "hold" },
  { ...good, type: 1 },
  { ...good, qty: 1 },
  { ...good, qty: "-1" },
  { ...good, price: null },
  { ...good, price: "1." },
  { ...good, tif: "fok" },
  { ...good, postOnly: null },
  { ...good, clientOrderId: "" },
  { ...good, clientOrderId: "a".repeat(65) },
  { ...good, clientOrderId: "é" },
  { ...good, price: undefined },
  { ...good, type: "market" },
  { ...good, type: "market", price: undefined, postOnly: true },
  `\ufeff${JSON.stringify(good)}`,
  "x".repeat(1_000_001),
];

const idempotent = (w: World): Record<string, string>[] => [
  ...few(w),
  { "idempotency-key": "one" },
  { "idempotency-key": "k".repeat(256) },
  { authorization: `Bearer ${trader(w)}`, "idempotency-key": "one" },
  { origin: "https://evil.rmhstudios.com", "sec-fetch-site": "same-site" },
];
const unkeep = async ({ db }: World) => {
  await forget();
  await db.query(`delete from site_idempotency_key where idempotency = 'one'`);
  await db.query(`delete from api_idempotency_key where idempotency = 'one'`);
};
const kept = () => [
  {
    text: `select idempotency, method, path, "requestHash", "statusCode" from site_idempotency_key where idempotency = 'one' order by "userId"`,
  },
  {
    text: `select idempotency, method, path, "requestHash", "statusCode" from api_idempotency_key where idempotency = 'one' order by "keyId"`,
  },
];

const share = "/api/rmexchange/share/preview";
const closed = (symbol: string, orderId: string | number) =>
  `${share}?kind=closed&symbol=${symbol}&orderId=${orderId}`;
const open = (symbol: string) => `${share}?kind=open&symbol=${symbol}`;

export const exchange: Domain = {
  name: "exchange",
  async seed(w) {
    world = w;
    listen();
    const { member, other } = w.ids;
    await insert(w.db, "developer_api_key", [
      {
        id: `${member}-key-trader`,
        userId: member,
        name: "trader",
        prefix: "rmh_live_abcde",
        hashedKey: createHash("sha256").update(trader(w)).digest("hex"),
        scopes: ["read:market", "read:account", "trade:orders"],
        testMode: false,
        createdAt: new Date(Date.UTC(2026, 0, 2)),
        allowedCidrs: [],
      },
    ]);
    await w.db.query(
      `insert into user_profile (id, "userId", "displayName", "hideFromLeaderboards", "updatedAt")
       values ($1, $2, 'Display "Name" 🚀', false, now()), ($3, $4, null, true, now())
       on conflict ("userId") do update set "displayName" = excluded."displayName",
         "hideFromLeaderboards" = excluded."hideFromLeaderboards"`,
      [`${member}-xp`, member, `${other}-xp`, other],
    );
    return {};
  },
  cases: [
    ...reads("/api/v1/exchange/account", []),
    ...reads(
      "/api/v1/exchange/fills",
      q(
        "/api/v1/exchange/fills",
        "symbol=PEAR&limit=2&before=9&x=1",
        "limit=0",
        "limit=501",
        "limit=1.5",
        "limit=abc",
        "limit=",
        "limit=Infinity",
        "limit=1e300",
        "limit=0x1F",
        "symbol=a",
        "before=x",
        "symbol=NO",
        "symbol=DOWN",
        "limit=1&limit=3",
      ),
    ),
    ...reads("/api/v1/exchange/firms", []),
    ...reads("/api/v1/exchange/markets", []),
    ...reads(
      "/api/v1/exchange/news",
      q(
        "/api/v1/exchange/news",
        "symbol=PEAR&limit=200&before=1",
        "limit=201",
        "symbol=",
        ...ODD.map((s) => `symbol=${s}`),
        "symbol=SLOW",
      ),
    ),
    ...reads(
      "/api/v1/exchange/orders",
      q(
        "/api/v1/exchange/orders",
        "status=open&symbol=PEAR&limit=500",
        "status=all",
        "status=x",
        "limit=501",
        "symbol=NO",
      ),
    ),
    ...reads("/api/v1/exchange/seasons/current", []),
    ...reads(`${M}/PEAR/book`, [
      `${M}/PEAR/book?depth=100`,
      `${M}/PEAR/book?depth=101`,
      `${M}/pear/book?depth=0`,
      `${M}/BAD/book`,
      `${M}/DOWN/book`,
      `${M}/NO/book`,
      `${M}/TOOLONGSYM/book`,
    ]),
    ...reads(`${M}/PEAR/candles?interval=1m`, [
      `${M}/PEAR/candles`,
      `${M}/PEAR/candles?interval=2m`,
      `${M}/PEAR/candles?interval=1d&from=1&to=2026-01-01T00:00:00.000Z&limit=1000`,
      `${M}/PEAR/candles?interval=1h&from=x`,
      `${M}/PEAR/candles?interval=1h&to=`,
      `${M}/PEAR/candles?interval=1h&limit=1001`,
      `${M}/WALL/candles?interval=1h`,
    ]),
    ...reads(`${M}/PEAR/ticker`, [
      `${M}/BAD/ticker`,
      `${M}/EMPTY/ticker`,
      `${M}/a/ticker`,
    ]),
    ...reads(`${M}/PEAR/trades`, [
      `${M}/PEAR/trades?limit=1000&before=12345678901234567890`,
      `${M}/PEAR/trades?before=123456789012345678901`,
      `${M}/PEAR/trades?limit=1001`,
    ]),
    ...reads("/api/v1/exchange/index/RMH20/candles?interval=5m", [
      "/api/v1/exchange/index/RMH20/candles",
      "/api/v1/exchange/index/x/candles?interval=5m",
    ]),
    ...reads(
      "/api/v1/exchange/leaderboard",
      q("/api/v1/exchange/leaderboard", "season=3", "season=x"),
    ),
    {
      endpoint: "POST /api/v1/exchange/orders",
      paths: ["/api/v1/exchange/orders"],
      headers: idempotent,
      bodies,
      before: unkeep,
      rows: kept,
      unstable: ["request_id"],
    },
    {
      endpoint: "DELETE /api/v1/exchange/orders",
      paths: [
        "/api/v1/exchange/orders",
        ...q(
          "/api/v1/exchange/orders",
          "symbol=PEAR",
          "symbol=x",
          "symbol=NO",
          "symbol=DOWN",
        ),
      ],
      headers: idempotent,
      before: unkeep,
      rows: kept,
      unstable: ["request_id"],
    },
    {
      endpoint: "DELETE /api/v1/exchange/orders/$id",
      paths: ["7", "404", "x", "123456789012345678901"].map(
        (id) => `/api/v1/exchange/orders/${id}`,
      ),
      headers: idempotent,
      before: unkeep,
      rows: kept,
      unstable: ["request_id"],
    },
    {
      endpoint: "POST /api/v1/exchange/stream-token",
      paths: ["/api/v1/exchange/stream-token"],
      headers: (w) => [{}, ...presented(w), ...few(w)],
      before: forget,
      // The token holds the second it was made in.
      unstable: ["request_id", "token", "exp"],
    },
    {
      endpoint: `GET ${share}`,
      paths: [
        closed("PEAR", 100),
        closed("PEAR", 101),
        closed("PEAR", 5),
        closed("RMHC", 100),
        closed("GSAX", 100),
        closed("JNJS", 77),
        closed("NVY", 100),
        closed("ZZZZ", 1),
        closed("pear", 1),
        closed("PEAR", "x"),
        `${share}?kind=closed&symbol=PEAR`,
        `${share}?kind=x&symbol=PEAR`,
        share,
        open("PEAR") + "&orderId=nonsense",
        open("RMHC"),
        open("TSLO"),
        open("CHIL"),
        open("WALL"),
        open("ABIT"),
        open("BETA"),
      ],
      readers: ["nobody", "member", "other", "admin"],
      before: forget,
      // An open position is priced at the moment it is asked.
      unstable: ["exitAt", "createdAt"],
    },
    {
      endpoint: `GET ${share}`,
      paths: [closed("HODL", 1)],
      readers: ["member"],
      before: forget,
    },
  ],
};
