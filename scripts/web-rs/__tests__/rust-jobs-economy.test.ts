/**
 * The economy jobs of `rmh-jobs` (web-rs/crates/jobs/src/economy.rs) beside the Node handlers, and each money job run
 * twice at once. How to run it: ./jobs-harness.ts.
 */
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { gunzipSync, gzipSync } from 'node:zlib';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { drawExchange } from '@/lib/gifting/secret-santa';
import { NOTICE_TEMPLATES } from '@/lib/notifications/notice-keys';
import { SHOP_ITEMS } from '@/lib/shop/catalog';
import { NAMES } from '@/server/jobs/rust-names/economy';
import { ACHIEVEMENTS } from '@/lib/achievements/catalog';
import { games } from '@/lib/catalog';
import { QUESTS } from '@/lib/quests/catalog';
import { POOL as ARCADE_POOL } from '@/lib/quests/arcade';
import { GAME_SCORE_RULES } from '@/lib/game/registry';
import { HONOURED_SETTINGS } from '@/lib/game/assist';
import { ACHIEVEMENT_GROUP_BY_GAME_ID } from '@/lib/games/achievement-groups';
import { SEASON_EPOCH, SEASON_MS } from '@/lib/seasons/clock';
import { ago, NOW, jobsDatabase } from './jobs-harness';

const { url, client, rust, compare } = jobsDatabase('economy');

/** The queues with a comparison of their own, below. */
const OWN = ['engagement.progression', 'arcade.rivals'];

/** What `rmh-jobs` reads of the Vite build: the shop and the notices, the rest empty. */
const build = join(mkdtempSync(join(tmpdir(), 'rmh-jobs-')), 'web-rs.json');
writeFileSync(
  build,
  JSON.stringify({
    api: {
      cosmetics: {},
      announcements: { games: [], apps: [] },
      postCard: '',
      tools: [],
      shortcuts: [],
      assistedGames: [],
      storyCard: '',
      articleAds: false,
      businesses: [],
      games: Object.fromEntries([...games].reverse().map((g) => [g.id, { title: g.title, href: g.href, image: null }])),
      releases: {},
      mapGames: [],
      mapApps: [],
      officialBuilds: null,
      savedGames: [],
      achievements: ACHIEVEMENTS,
      cdn: '',
      faces: {},
      shop: SHOP_ITEMS,
      themes: { official: {}, fallback: null },
      titles: {},
      zones: {},
      diacritics: [],
      notices: NOTICE_TEMPLATES,
      progress: {
        quests: QUESTS,
        arcade: ARCADE_POOL,
        scoreRules: GAME_SCORE_RULES,
        achievementGames: Object.fromEntries(
          Object.entries(ACHIEVEMENT_GROUP_BY_GAME_ID).map(([gameId, group]) => [group, gameId]),
        ),
        assistHonoured: HONOURED_SETTINGS,
        seasonEpoch: SEASON_EPOCH,
        seasonMs: SEASON_MS,
      },
    },
  }),
);
const env = { WEB_RS_BUILD: build };

const TABLES = [
  'user',
  'user_profile',
  'coin_transaction',
  'notification',
  'community_goal',
  'community_goal_pledge',
  'scheduled_gift',
  'user_inventory',
  'wishlist_entry',
  'listing',
  'user_birthday',
  'follow',
  'gift_exchange',
  'gift_exchange_member',
  'community',
  'rmheet',
  'community_challenge',
  'community_challenge_entry',
  'community_flair',
  'community_post_flair',
  'exchange_trade',
  'exchange_news',
  'exchange_firm_stats',
  'exchange_archive',
];

const paid = SHOP_ITEMS.filter((item) => item.price > 0 && !item.requiresTier);
const [first, second, third] = paid;

function seed(): string[] {
  const at = (days: number, ms = 0) => `'${ago(days, ms)}'`;
  const users = ['a', 'b', 'c', 'd', 'e'];
  const today = { month: NOW.getUTCMonth() + 1, day: NOW.getUTCDate() };
  const year = NOW.getUTCFullYear();
  const goal = (id: string, status: string, days: number) =>
    `insert into community_goal(id,title,unlock,"targetCoins",deadline,status,"createdById") values ('${id}','T','U',100,${at(days)},'${status}','a')`;
  const pledge = (goalId: string, who: string, coins: number, refunded = 'null') =>
    `insert into community_goal_pledge("goalId","userId",coins,"refundedAt") values ('${goalId}','${who}',${coins},${refunded})`;
  const gift = (id: string, to: string | null, item: string, days: number, status = 'SCHEDULED') =>
    `insert into scheduled_gift(id,"senderId","recipientId","itemId",price,"deliverAt",status) values ('${id}','a',${to ? `'${to}'` : 'null'},'${item}',7,${at(days)},'${status}')`;
  const wish = (
    id: string,
    who: string,
    item: string,
    target: number | null,
    seen: number | null,
    key: string | null = null,
    kind = 'shop_item',
  ) =>
    `insert into wishlist_entry(id,"userId","entityType","entityId","targetPrice","lastSeenPrice","lastAlertKey") values ('${id}','${who}','${kind}','${item}',${target},${seen},${key ? `'${key}'` : 'null'})`;
  const member = (exchange: string, who: string, extra = 'null', tracks = 'null') =>
    `insert into gift_exchange_member(id,"exchangeId","userId","excludeIds",tracks) values ('${exchange}-${who}','${exchange}','${who}',${extra},${tracks})`;
  const exchange = (id: string, kind: string, days: number) =>
    `insert into gift_exchange(id,"organizerId",kind,title,"drawAt","revealAt") values ('${id}','a','${kind}','Swap',${at(days)},${at(-9)})`;
  return [
    ...users.map(
      (id) =>
        `insert into "user"(id,name,handle,"updatedAt") values ('${id}',${id === 'b' ? 'null' : `'N${id}'`},'h${id}',${at(1)})`,
    ),
    `insert into user_profile(id,"userId",coins,"updatedAt") values ('pb','b',50,${at(1)})`,

    goal('g1', 'OPEN', 1),
    goal('g2', 'OPEN', -1),
    goal('g3', 'REFUNDING', 3),
    goal('g4', 'FUNDED', 3),
    pledge('g1', 'b', 5),
    pledge('g1', 'c', 6),
    pledge('g1', 'b', 7),
    pledge('g1', 'd', 8, at(2)),
    pledge('g2', 'b', 9),
    pledge('g3', 'e', 10),
    pledge('g4', 'e', 11),

    gift('s1', 'b', first!.id, 1),
    gift('s2', 'c', second!.id, 1),
    gift('s3', 'd', 'no-such-item', 1),
    gift('s4', null, first!.id, 1),
    gift('s5', 'd', third!.id, -1),
    gift('s6', 'd', third!.id, 1, 'CANCELLED'),
    `insert into user_inventory(id,"userId","itemId",kind) values ('i1','c','${second!.id}','${second!.kind}')`,

    wish('w1', 'b', first!.id, null, first!.price + 5),
    wish('w2', 'c', first!.id, first!.price, null),
    wish('w3', 'c', second!.id, 999999, 999999),
    wish('w4', 'd', third!.id, third!.price, third!.price, `target:${third!.price}`),
    wish('w5', 'd', 'frame-x', 40, 90, null, 'market_cosmetic'),
    wish('w6', 'e', 'frame-none', 40, 90, null, 'market_cosmetic'),
    // Every item of the shop, so that today's featured ones are among them.
    ...paid.slice(0, 120).map((item, n) => wish(`x${n}`, 'e', item.id, null, null)),
    ...[40, 30].map(
      (price) =>
        `insert into listing(id,kind,"sellerId","priceCoins","itemId","inventoryId") values ('l${price}','COSMETIC','a',${price},'frame-x','inv${price}')`,
    ),

    `insert into user_birthday("userId",month,day,"lastNotifiedYear","updatedAt") values ('a',${today.month},${today.day},null,${at(1)}),('b',${today.month},${today.day},${year - 1},${at(1)}),('c',${today.month},${today.day},${year},${at(1)})`,
    ...['b:a', 'c:a', 'a:b', 'd:c'].map((pair) => {
      const [from, to] = pair.split(':');
      return `insert into follow(id,"followerId","followingId") values ('${pair}','${from}','${to}')`;
    }),

    exchange('x1', 'GIFT', 1),
    exchange('x2', 'GIFT', 1),
    exchange('x3', 'MIXTAPE', 1),
    exchange('x4', 'GIFT', -1),
    ...users.map((who) => member('x1', who, who === 'a' ? "'{b}'" : 'null')),
    member('x2', 'a'),
    member('x2', 'b'),
    ...['a', 'b', 'c'].map((who) => member('x3', who, 'null', `'[{"t":1}]'`)),
    member('x3', 'd', 'null', "'[]'"),
    member('x4', 'a'),

    `insert into community(id,slug,name,"createdById") values ('k','kay','K','a'),('m','em','M','a')`,
    `insert into community_flair(id,"communityId",name) values ('old','m','Challenge winner')`,
    ...['p1', 'p2', 'p3', 'p4'].map(
      (id) => `insert into rmheet(id,"userId",content,"updatedAt") values ('${id}','a','x',${at(1)})`,
    ),
    ...(
      [
        ['h1', 'k', 1],
        ['h2', 'm', 1],
        ['h3', 'k', 1],
        ['h4', 'k', -1],
      ] as const
    ).map(
      ([id, where, days]) =>
        `insert into community_challenge(id,"communityId",title,prompt,"submitEndsAt","voteEndsAt","createdById") values ('${id}','${where}','C','P',${at(3)},${at(days)},'a')`,
    ),
    // A tie of votes goes to the earlier entry; an entry nobody voted for wins nothing.
    ...(
      [
        ['e1', 'h1', 'p1', 'b', 3, 1],
        ['e2', 'h1', 'p2', 'c', 3, 2],
        ['e3', 'h2', 'p3', 'd', 1, 1],
        ['e4', 'h3', 'p4', 'e', 0, 1],
      ] as const
    ).map(
      ([id, challenge, post, who, votes, days]) =>
        `insert into community_challenge_entry(id,"challengeId","postId","userId","voteCount","createdAt") values ('${id}','${challenge}','${post}','${who}',${votes},${at(days)})`,
    ),
  ];
}

/** The archive's test fills its own tables instead. */
let seeding: (() => string[]) | undefined;

const { reset, snapshot } = compare({
  tables: TABLES,
  seed: () => (seeding ?? seed)(),
  register: async () => [
    (await import('@/lib/economy/jobs.server')).registerEconomyCrons,
    (await import('@/lib/gifting/jobs.server')).registerGiftingCrons,
    (await import('@/lib/communities/jobs.server')).registerCommunityCrons,
  ],
  // The exchange's two have their own seed and fakes, below.
  jobs: NAMES.filter((name) => !name.startsWith('exchange') && !OWN.includes(name)).map((name) => ({
    name,
    env,
  })),
  // Ids each side makes, clocks of its own (Node's defaults are of its frozen clock, the database's of its own), and
  // the draw's random seed with what follows from it.
  clocked: {
    notification: ['id', 'createdAt'],
    coin_transaction: ['id', 'createdAt'],
    user_profile: ['id', 'createdAt', 'updatedAt'],
    user_inventory: ['id', 'acquiredAt'],
    user_birthday: ['updatedAt'],
    gift_exchange: ['seed', 'drawnAt'],
    gift_exchange_member: ['recipientId'],
    community_flair: ['id', 'createdAt'],
    community_post_flair: ['flairId', 'createdAt'],
    exchange_archive: ['md5', 'bytes', 'verified_at'],
  },
});

const rows = async (sql: string) => (await client.query(sql)).rows;

describe.skipIf(!url)('economy jobs in Rust', () => {
  it('draws what the TypeScript draws from the stored seed', async () => {
    await reset();
    await rust(['run', 'gifting.exchange-draws', String(NOW.getTime())], env);
    for (const [id, members, exclusions] of [
      [
        'x1',
        ['a', 'b', 'c', 'd', 'e'],
        [
          ['a', 'b'],
          ['b', 'a'],
        ],
      ],
      ['x3', ['a', 'b', 'c'], []],
    ] as const) {
      const [{ seed: stored }] = await rows(`select seed from gift_exchange where id='${id}'`);
      const expected = drawExchange({ members, exclusions, seed: stored });
      expect(expected.ok).toBe(true);
      const got = await rows(
        `select "userId" g, "recipientId" r from gift_exchange_member where "exchangeId"='${id}' and "recipientId" is not null`,
      );
      expect(new Map(got.map((row) => [row.g, row.r]))).toEqual(expected.ok && expected.assignments);
    }
  }, 60_000);

  it('never pays or gives twice when run twice at once', async () => {
    for (const name of NAMES.filter((n) => !OWN.includes(n))) {
      const run = () => rust(['run', name, String(NOW.getTime())], env);
      await reset();
      // One may lose a race and fail (the queue tries it again); the rows are what count.
      await Promise.allSettled([run(), run()]);
      await run();
      const [atOnce] = await snapshotCounts();
      await reset();
      for (let n = 0; n < 3; n++) await run();
      const [inTurn] = await snapshotCounts();
      // A later wishlist run may tell an entry's next reason (price, target, today's shop), as Node's does, so two
      // runs at once need only say no more than runs in turn.
      if (name === 'economy.wishlist-alerts') {
        expect(Number(atOnce.notices), name).toBeLessThanOrEqual(Number(inTurn.notices));
        atOnce.notices = inTurn.notices;
      }
      expect(atOnce, name).toEqual(inTurn);
    }
  }, 120_000);
});

async function snapshotCounts() {
  return rows(`select
    (select sum(coins)::text from user_profile) coins,
    (select count(*)::text from coin_transaction) moves,
    (select count(*)::text from user_inventory) items,
    (select count(*)::text from notification) notices,
    (select count(*)::text from community_flair) flairs`);
}

// ─── the exchange: a fake rmx-server and a fake object store, one local server ───

const objects = new Map<string, Buffer>();
let asked: string[] = [];
let uploads = 0;

const MINUTE = 60_000;
const nowMinute = Math.floor(NOW.getTime() / MINUTE) * MINUTE;
const market = (symbol: string, status = 'open', kind = 'stock') => ({
  symbol,
  name: symbol,
  kind,
  sector: 'tech',
  tickSize: '0.01',
  qtyDecimals: kind === 'stock' ? 0 : 4,
  status,
  nextChange: null,
});
const ticker = (symbol: string) => ({
  symbol,
  last: '101.00',
  bid: '100.99',
  ask: '101.01',
  bidSize: '5',
  askSize: '5',
  sessionOpen: true,
  high: null,
  low: null,
  volume: '10',
  change: null,
  changePct: null,
  ts: NOW.getTime(),
});
/** Sixty minutes that rose from 95 to 101. */
const candles = Array.from({ length: 60 }, (_, i) => {
  const c = (95 + (i * 6) / 59).toFixed(2);
  return { t: nowMinute - (59 - i) * MINUTE, o: c, h: c, l: c, c, v: '1' };
});
const position = (symbol: string, qty: string, avgPx: string) => ({
  symbol,
  qty,
  avgPx,
  last: '101.00',
  unrealizedPnl: '0.00',
});
const account = (bot: string) => ({
  cash: '50000.00',
  reserved: '100.00',
  equity: '100000.00',
  positions: bot === 'tb' ? [position('PEAR', '10', '100.00')] : bot === 'te' ? [position('PEAR', '7', '140.00')] : [],
  season: { id: 1, startsAt: 0, endsAt: 1 },
  feeTier: 0,
  volume30d: '0.00',
  nextTierAt: null,
});
const openOrder = (id: string, side: string, price: string) => ({
  id,
  symbol: 'PEAR',
  side,
  type: 'limit',
  price,
  qty: '3',
  filledQty: '0',
  tif: 'gtc',
  status: 'open',
});

const server = createServer((request, response) => {
  const chunks: Buffer[] = [];
  request.on('data', (chunk: Buffer) => chunks.push(chunk));
  request.on('end', () => {
    const body = Buffer.concat(chunks);
    const url = new URL(request.url!, 'http://x');
    const bot = String(request.headers['x-rmx-account'] ?? '');
    const answer = (data: unknown, status = 200) => {
      response.writeHead(status, { 'content-type': 'application/json' });
      response.end(JSON.stringify(data));
    };
    if (url.pathname.startsWith('/bucket/')) {
      const key = decodeURIComponent(url.pathname.slice('/bucket/'.length));
      if (request.method === 'PUT') {
        uploads++;
        objects.set(key, body);
        response.writeHead(200).end();
        return;
      }
      const held = objects.get(key);
      if (!held) {
        response.writeHead(404).end();
        return;
      }
      response.writeHead(200, {
        'content-length': held.length,
        etag: `"${createHash('md5').update(held).digest('hex')}"`,
      });
      response.end(request.method === 'HEAD' ? undefined : held);
      return;
    }
    if (request.headers['x-rmx-internal'] !== 's3cret') return answer({}, 401);
    const sent = body.length
      ? JSON.stringify(Object.entries(JSON.parse(body.toString())).sort(([a], [b]) => a.localeCompare(b)))
      : '';
    asked.push(`${request.method} ${url.pathname}?${url.searchParams} ${bot} ${sent}`);
    const path = url.pathname.slice('/v1/'.length).split('/');
    if (path[0] === 'markets' && path.length === 1)
      return answer([market('PEAR'), market('RMHC', 'open', 'crypto'), market('NVY', 'closed')]);
    if (path[2] === 'ticker') return answer(ticker(path[1]!));
    if (path[2] === 'candles') return answer(candles);
    if (path[0] === 'news')
      return answer([
        {
          id: '7',
          ts: nowMinute - 20 * MINUTE,
          symbols: ['PEAR'],
          headline: 'Up',
        },
      ]);
    if (path[0] === 'account') return answer(account(bot));
    if (path[0] === 'orders' && request.method === 'GET')
      return answer(bot === 'tb' ? [openOrder('11', 'buy', '100.74'), openOrder('12', 'sell', '150.00')] : []);
    if (request.method === 'DELETE') return answer({});
    // One bot is refused by the exchange.
    if (bot === 'tc') return answer({ error: { code: 'insufficient_funds' } }, 422);
    return answer({ ...openOrder('99', 'buy', '1.00'), id: '99' });
  });
});

let origin = '';
beforeAll(async () => {
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  origin = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});
afterAll(() => {
  server.close();
});

const recorded = mkdtempSync(join(tmpdir(), 'rmx-archive-'));
const day = (back: number) => ago(back).slice(0, 10);
for (const [dataset, back, name] of [
  ['bbo', 2, '00.csv.gz'],
  ['bbo', 2, '01.csv.gz'],
  ['depth', 2, '00.csv.gz'],
  ['depth', 2, '01.csv.gz.part'],
] as const) {
  mkdirSync(join(recorded, dataset, day(back)), { recursive: true });
  writeFileSync(join(recorded, dataset, day(back), name), gzipSync(`${name},PEAR,1,2,3,4\n`));
}

const rmxEnv = () => ({
  ...env,
  RMX_URL: origin,
  RMX_INTERNAL_SECRET: 's3cret',
  DEEPSEEK_API_KEY: 'unused',
});
const archiveEnv = () => ({
  ...rmxEnv(),
  S3_ENDPOINT: origin,
  S3_BUCKET: 'bucket',
  S3_ACCESS_KEY_ID: 'a',
  S3_SECRET_ACCESS_KEY: 'b',
  S3_REGION: 'auto',
  EXCHANGE_ARCHIVE_DIR: recorded,
});

const archiveSeed = () => [
  ...[
    [1, 'PEAR', 12345, 10, 3],
    [2, 'RMHC', 5, 12345, 2],
    [3, 'PEAR', 100, 1, 2],
    [4, 'PEAR', 100, 1, 0],
  ].map(
    ([id, symbol, price, qty, back]) =>
      `insert into exchange_trade(id,seq,symbol,price,qty,aggressor,maker_order_id,taker_order_id,ts) values (${id},${id},'${symbol}',${price},${qty},'buy',1,2,'${ago(back as number)}')`,
  ),
  `insert into exchange_news(ts,symbols,headline) values ('${ago(2)}','{PEAR,NVY}','A "big", day' || chr(13) || chr(10) || 'indeed'), ('${ago(2, 5)}',null,'Plain')`,
  `insert into exchange_firm_stats(firm_id,ts,equity,pnl_day,pnl_season,volume,market_share,avg_spread_bp) values ('b','${ago(2)}',100,-5,0,7,1234,0.125), ('a','${ago(2)}',1,2,3,4,5,1.005)`,
];

async function nodeHandler(register: (boss: never) => Promise<unknown>, name: string, vars: Record<string, string>) {
  let handler: (() => Promise<unknown>) | undefined;
  // The bots' registration reads the environment, and so do the handlers.
  for (const [key, value] of Object.entries(vars)) vi.stubEnv(key, value);
  await register({
    createQueue: async () => undefined,
    schedule: async () => undefined,
    work: async (queue: string, run: () => Promise<unknown>) => {
      if (queue === name) handler = run;
    },
  } as never);
  vi.useFakeTimers({ toFake: ['Date'], now: NOW });
  try {
    await handler!();
  } finally {
    vi.useRealTimers();
    vi.unstubAllEnvs();
  }
}

const unpacked = () =>
  Object.fromEntries(
    [...objects].map(([key, body]) => [key, (key.endsWith('.gz') ? gunzipSync(body) : body).toString()]),
  );

describe.skipIf(!url)('the exchange jobs in Rust, beside Node', () => {
  it('archives the files and rows that Node archives, once', async () => {
    // Registering reads nothing of the environment.
    vi.stubEnv('RMX_URL', origin);
    const { registerExchangeArchiveCron } = await import('@/lib/exchange/archive.server');
    seeding = archiveSeed;
    const rowsNow = async () => ({
      exchange_archive: (await snapshot()).exchange_archive!,
    });
    const run = () => rust(['run', 'exchange.archive', String(NOW.getTime())], archiveEnv());

    await reset();
    objects.clear();
    await nodeHandler(registerExchangeArchiveCron, 'exchange.archive', archiveEnv());
    const node = [await rowsNow(), unpacked()] as const;
    expect(Object.keys(node[1]).length).toBeGreaterThan(8);

    await reset();
    objects.clear();
    await run();
    const strip = (rows: Record<string, string[]>) =>
      rows.exchange_archive!.map((row) => {
        const read = JSON.parse(row);
        delete read.md5;
        delete read.bytes;
        delete read.verified_at;
        return JSON.stringify(read);
      });
    expect(strip(await rowsNow()).sort()).toEqual(strip(node[0]).sort());
    expect(unpacked()).toEqual(node[1]);
    // What is recorded is what is stored.
    for (const row of await rows(`select key, md5 from exchange_archive`))
      expect(createHash('md5').update(objects.get(row.key)!).digest('hex')).toBe(row.md5);

    // A second run uploads nothing.
    const before = uploads;
    await run();
    expect(uploads).toBe(before);

    // Two at once: the same bytes under the same keys, one row a day.
    await reset();
    objects.clear();
    await Promise.all([run(), run()]);
    expect(strip(await rowsNow()).sort()).toEqual(strip(node[0]).sort());
    expect(unpacked()).toEqual(node[1]);
    seeding = undefined;
  }, 120_000);

  it('trades as the Node runner trades', async () => {
    const bots = ['ta', 'tb', 'tc', 'td', 'te', 'tf', 'tg'];
    const common = {
      symbols: ['PEAR'],
      orderPctEquity: 3,
      maxPositionPct: 20,
      holdingMinutes: 600,
      stopLossPct: 5,
      takeProfitPct: 50,
      actEverySec: 3600,
      orderStyle: 'marketable',
      note: 'n',
    };
    const strategies: Record<string, object> = {
      ta: {
        ...common,
        kind: 'momentum',
        lookbackMin: 30,
        thresholdPct: 1,
        symbols: ['PEAR', 'RMHC', 'NVY'],
      },
      tb: {
        ...common,
        kind: 'passive_lp',
        orderStyle: 'resting_limit',
        halfSpreadBps: 25,
        levels: 3,
        inventoryLimitPct: 10,
      },
      tc: {
        ...common,
        kind: 'news_reactive',
        reactWithinMin: 60,
        fade: false,
        minMovePct: 0.5,
      },
      td: {
        ...common,
        kind: 'rebalancer',
        symbols: ['RMHC'],
        weights: { RMHC: 0.1 },
        bandPct: 5,
      },
      te: { ...common, kind: 'breakout', lookbackMin: 30, bufferPct: 1 },
      tf: { kind: 'nonsense' },
      tg: { ...common, kind: 'dip_buyer', lookbackMin: 30, dropPct: 1 },
    };
    const reset = async () => {
      await client.query(`truncate exchange_bot_trader, bot_worker_settings, "user" cascade`);
      await client.query(
        `insert into bot_worker_settings(id,"tradersEnabled","traderBotOrdersPerMin","updatedAt") values ('default',true,3,'${ago(1)}')`,
      );
      for (const [n, bot] of bots.entries()) {
        await client.query(
          `insert into "user"(id,name,"isBot","updatedAt") values ('${bot}','${bot}',true,'${ago(1)}')`,
        );
        await client.query(
          `insert into exchange_bot_trader("botId",tier,strategy,state,"createdAt") values ('${bot}','${bot === 'tb' ? 'skilled' : 'average'}','${JSON.stringify(strategies[bot])}','{"shared":["1"],"openedAt":{"OLD":1}}','${ago(1, -n)}')`,
        );
      }
    };
    const look = async () => ({
      asked: [...asked].sort().map((line) =>
        // The candles of the last four hours, by each side's own clock.
        line.replace(/from=\d+/, 'from=T'),
      ),
      traders: await rows(
        `select "botId", state, equity, "ordersDay", "ordersToday", "nextLookAt" > '${ago(-0.01)}' later from exchange_bot_trader order by "botId"`,
      ),
    });
    const { registerExchangeBotJobs } = await import('@/lib/exchange-bots/jobs.server');

    await reset();
    asked = [];
    await nodeHandler(registerExchangeBotJobs as never, 'exchange-bots.run', rmxEnv());
    const node = await look();
    expect(node.asked.filter((l) => l.startsWith('POST')).length).toBeGreaterThan(2);
    expect(node.asked.some((l) => l.startsWith('DELETE'))).toBe(true);

    await reset();
    asked = [];
    await rust(['run', 'exchange-bots.run', String(NOW.getTime())], rmxEnv());
    expect(await look()).toEqual(node);
  }, 150_000);
});

// ─── what one action earns ───

const member = (id: string) => `insert into "user"(id,name,"updatedAt") values ('${id}','Name ${id}','${ago(1)}')`;

const progression = (data: Record<string, unknown>) => ({ name: 'engagement.progression', env, data });

compare({
  tables: [
    'user',
    'user_profile',
    'user_season_progress',
    'user_achievement',
    'user_quest',
    'notification',
    'coin_transaction',
    'webhook_endpoint',
    'webhook_delivery',
  ],
  seed: () => [
    member('a'),
    `insert into user_profile(id,"userId",xp,"updatedAt") values ('pa','a',395,'${ago(1)}')`,
    `insert into webhook_endpoint(id,"userId",url,secret,events,"updatedAt") values ('w1','a','https://127.0.0.1:9/x','whsec_1','{post.liked}','${ago(1)}')`,
  ],
  register: async () => {
    const { runProgression } = await import('@/lib/social/engagement-effects.server');
    return [
      async (boss: { work: (name: string, run: unknown) => Promise<void> }) =>
        boss.work('engagement.progression', async (jobs: { data: never }[]) => {
          for (const job of jobs) await runProgression(job.data);
        }),
    ];
  },
  jobs: [
    progression({
      actorId: 'a',
      achievement: 'social.first_like_given',
      xp: 5,
      xpOnce: { kind: 'like', targetId: `one-${NOW.getTime()}` },
      questKey: 'like_given',
    }),
    progression({ actorId: 'a', achievement: 'social.posts_10', questKey: 'post' }),
    progression({ actorId: 'a', xp: 2000, webhook: { event: 'post.liked', data: { postId: 'p1' } } }),
    progression({ actorId: 'a', achievement: 'no.such', questKey: 'checkin', xp: 0 }),
  ],
  clocked: {
    notification: ['id', 'createdAt'],
    coin_transaction: ['id', 'createdAt'],
    user_profile: ['createdAt', 'updatedAt'],
    user_season_progress: ['createdAt', 'id', 'updatedAt'],
    user_achievement: ['id', 'createdAt', 'updatedAt', 'unlockedAt'],
    user_quest: ['id', 'createdAt', 'updatedAt', 'completedAt'],
    // Node's job may end before its first try is written.
    webhook_endpoint: ['failureCount', 'updatedAt', 'lastDeliveryAt', 'lastFailureAt'],
    // Each side makes its own id and writes it, with its own clock, into what it sends.
    webhook_delivery: ['id', 'payload', 'createdAt', 'nextAttemptAt', 'lastAttemptAt', 'error', 'durationMs'],
  },
});

// ─── the arcade's rivals ───

const BOARDS = ['VoidBreakerPlayer', 'NeonDriftwayPlayer', 'NightrailPlayer', 'SignalForgePlayer'];
const rivalPlayers = ['a', 'b', 'c', 'd', 'e', 'banned', 'off'];

function rivalSeed(): string[] {
  const when = `'${ago(1)}'`;
  const rival = (id: string, user: string, game: string, other: string, state: string, notified = 'null') =>
    `insert into arcade_rival(id,"userId","gameId","rivalUserId",state,"lastNotifiedAt","updatedAt") values ('${id}','${user}','${game}','${other}','${state}',${notified},${when})`;
  // b is the best, then c, a, d, e.
  const score: Record<string, number> = { a: 50, b: 90, c: 70, d: 30, e: 10, banned: 99, off: 98 };
  return [
    ...rivalPlayers.map(member),
    `update "user" set "bannedUntil"='${ago(-10)}' where id='banned'`,
    `insert into user_profile(id,"userId","hideFromLeaderboards","updatedAt") values ('po','off',true,${when})`,
    ...rivalPlayers.flatMap((user) => [
      ...BOARDS.map(
        (table) =>
          `insert into "${table}"(id,username,"userId","highScore","updatedAt") values (md5('${table}-${user}')::uuid,'u${user}','${user}',${score[user]},${when})`,
      ),
      `insert into synapse_storm_player(id,"userId","highScore","updatedAt") values (md5('ss-${user}')::uuid,'${user}',${score[user]},${when})`,
      `insert into "VegaPlayer"(id,username,"userId","highestLevel","updatedAt") values ('v-${user}','u${user}','${user}',${score[user]},${when})`,
      `insert into "LaundryPlayer"(id,username,"userId","highScore","updatedAt") values ('l-${user}','u${user}','${user}',${score[user]},${when})`,
      `insert into "Player"(id,username,"userId","totalScore","updatedAt") values ('s-${user}','u${user}','${user}',${score[user]},${when})`,
      `insert into game_stat("gameId","userId",username,score,"updatedAt") values ('cursed-logic','${user}',null,${score[user]},${when})`,
    ]),
    // a was ahead of b, who is above: told. Three boards for c, two for d.
    rival('r01', 'a', 'void-breaker', 'b', 'behind'),
    rival('r02', 'c', 'neon-driftway', 'b', 'behind'),
    rival('r03', 'c', 'nightrail', 'b', 'behind'),
    rival('r04', 'c', 'signal-forge', 'b', 'behind'),
    rival('r05', 'd', 'synapse-storm', 'a', 'behind'),
    rival('r06', 'd', 'vega', 'a', 'behind'),
    // Passed since: ahead becomes behind; still above stays ahead.
    rival('r07', 'b', 'laundry-sort', 'a', 'ahead'),
    rival('r08', 'e', 'slice-it', 'a', 'ahead'),
    // Told within the day: not again.
    rival('r09', 'e', 'cursed-logic', 'a', 'behind', `'${ago(0, 3_600_000)}'`),
    // Hidden or unknown: left alone.
    rival('r10', 'a', 'slice-it', 'banned', 'behind'),
    rival('r11', 'a', 'no-such-game', 'b', 'behind'),
    rival('r12', 'a', 'laundry-sort', 'off', 'behind'),
  ];
}

compare({
  tables: [
    'user',
    'user_profile',
    'arcade_rival',
    'notification',
    ...BOARDS,
    'synapse_storm_player',
    'VegaPlayer',
    'LaundryPlayer',
    'Player',
    'game_stat',
  ],
  seed: rivalSeed,
  register: async () => [(await import('@/lib/arcade/jobs.server')).registerArcadeCrons],
  jobs: [{ name: 'arcade.rivals', env }],
  clocked: {
    notification: ['id', 'createdAt'],
    arcade_rival: ['updatedAt', 'lastNotifiedAt'],
    user_profile: ['createdAt', 'updatedAt'],
  },
});

describe.skipIf(!url)('what one action earns, twice at once', () => {
  it('unlocks an achievement and pays for it once', async () => {
    await client.query('truncate "user" cascade');
    await client.query(member('a'));
    const data = JSON.stringify({ actorId: 'a', achievement: 'social.first_like_given' });
    const run = () => rust(['run', 'engagement.progression', String(NOW.getTime()), data], env);
    await Promise.all([run(), run()]);
    expect(
      await rows(`select
        (select count(*)::int from user_achievement where "unlockedAt" is not null) unlocked,
        (select count(*)::int from coin_transaction) moves,
        (select count(*)::int from notification) notices`),
    ).toEqual([{ unlocked: 1, moves: 1, notices: 1 }]);
  }, 60_000);
});
