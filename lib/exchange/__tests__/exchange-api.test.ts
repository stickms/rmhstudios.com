/**
 * RMexcHange edge (`/api/v1/exchange/*`), driven through the real route files, the real `withDeveloperApi` and the
 * real upstream client, against a stubbed rmx-server (`fetch`). Proves: the member forwarded upstream is always the
 * authenticated one (a client's own `X-RMX-Account` or body `account` never is); scopes (`trade:orders` for order
 * entry, a key wins over a cookie); anonymous market data and 401 on everything else; rmx-server's error codes pass
 * through in the API's envelope; 503 `exchange_unavailable` when it is down, misconfigured or off-contract; unknown
 * response fields are stripped; Idempotency-Key replays; and stream tokens verify and expire.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf, type TestHandler } from '@/lib/__tests__/api-handlers-of';

type Json = ReturnType<typeof JSON.parse>;
const h = vi.hoisted(() => ({
  scopes: [] as string[],
  session: null as null | { user: { id: string } },
  limited: false,
  tier: 'free' as string,
  rlCalls: [] as { identity: string; limit: number; windowMs: number; prefix?: string }[],
  apiIdem: new Map<string, Record<string, unknown>>(),
  siteIdem: new Map<string, Record<string, unknown>>(),
}));

vi.mock('@/lib/api/developer-auth.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/api/developer-auth.server')>()),
  authenticateApiKey: async () => ({
    ok: true,
    userId: 'key-owner',
    tier: 'enterprise',
    keyId: 'key_1',
    scopes: h.scopes,
    testMode: false,
    allowedCidrs: [],
    rateLimitPerMinute: null,
    adminRateLimitPerMinute: null,
  }),
  touchApiKeyLastUsed: () => undefined,
}));
vi.mock('@/lib/entitlements', async (orig) => ({
  ...(await orig<typeof import('@/lib/entitlements')>()),
  getUserTier: async () => h.tier,
}));
vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: async () => h.session } } }));
vi.mock('@/lib/redis.server', () => ({ redisRateLimit: async () => null, redisIncrBy: async () => null }));
vi.mock('@/lib/api/usage.server', () => ({ recordUsage: vi.fn() }));
vi.mock('@/lib/game/leaderboard-privacy.server', () => ({
  leaderboardHiddenUserIds: async () => new Set(['u-hidden']),
}));
vi.mock('@/lib/rate-limit.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/rate-limit.server')>()),
  checkRateLimit: async (identity: string, o: { limit: number; windowMs: number; prefix?: string }) => {
    h.rlCalls.push({ identity, limit: o.limit, windowMs: o.windowMs, prefix: o.prefix });
    return { allowed: !h.limited, retryAfter: 2, limit: o.limit, remaining: 0, reset: Date.now() + 1000 };
  },
}));
vi.mock('@tanstack/react-router', () => ({ createFileRoute: () => (config: unknown) => ({ options: config }) }));
vi.mock('@/lib/db.server', () => {
  const key = (w: { keyId_idempotency?: { idempotency: string }; userId_idempotency?: { idempotency: string } }) =>
    (w.keyId_idempotency ?? w.userId_idempotency)!.idempotency;
  return {
    db: {
      apiIdempotencyKey: {
        findUnique: async (a: { where: never }) => h.apiIdem.get(key(a.where)) ?? null,
        create: async (a: { data: { idempotency: string } }) => void h.apiIdem.set(a.data.idempotency, a.data),
        deleteMany: async () => ({ count: 0 }),
      },
      siteIdempotencyKey: {
        findUnique: async (a: { where: never }) => h.siteIdem.get(key(a.where)) ?? null,
        create: async (a: { data: { idempotency: string } }) =>
          void h.siteIdem.set(a.data.idempotency, { ...a.data, statusCode: null, createdAt: new Date() }),
        update: async (a: { where: never; data: Record<string, unknown> }) =>
          void Object.assign(h.siteIdem.get(key(a.where))!, a.data),
        delete: async (a: { where: never }) => void h.siteIdem.delete(key(a.where)),
      },
      user: {
        findMany: async () => [{ id: 'u-ada', name: 'Ada', handle: 'ada' }],
      },
    },
  };
});

const markets = handlersOf<TestHandler>((await import('@/app/routes/api/v1/exchange/markets')).Route);
const book = handlersOf<TestHandler>((await import('@/app/routes/api/v1/exchange/markets/$sym/book')).Route);
const account = handlersOf<TestHandler>((await import('@/app/routes/api/v1/exchange/account')).Route);
const orders = handlersOf<TestHandler>((await import('@/app/routes/api/v1/exchange/orders')).Route);
const orderById = handlersOf<TestHandler>((await import('@/app/routes/api/v1/exchange/orders/$id')).Route);
const fills = handlersOf<TestHandler>((await import('@/app/routes/api/v1/exchange/fills')).Route);
const indexCandles = handlersOf<TestHandler>((await import('@/app/routes/api/v1/exchange/index/$sym/candles')).Route);
const leaderboard = handlersOf<TestHandler>((await import('@/app/routes/api/v1/exchange/leaderboard')).Route);
const streamToken = handlersOf<TestHandler>((await import('@/app/routes/api/v1/exchange/stream-token')).Route);
const { mintStreamToken, verifyStreamToken } = await import('@/lib/exchange/stream-token.server');
const { hasExchangeColo } = await import('@/lib/entitlements/tiers');

const BASE = 'https://rmhstudios.com/api/v1/exchange';
const KEY = { authorization: 'Bearer rmh_live_x' };
const COOKIE = { cookie: 'better-auth.session_token=abc' };

type Upstream = { url: URL; method: string; headers: Headers; body: Json; signal?: AbortSignal | null };
let calls: Upstream[] = [];
let reply: (u: Upstream) => Response | Promise<Response>;

function req(path: string, init: { method?: string; headers?: Record<string, string>; body?: unknown } = {}) {
  return new Request(`${BASE}${path}`, {
    method: init.method ?? 'GET',
    headers: { ...(init.body !== undefined ? { 'content-type': 'application/json' } : {}), ...init.headers },
    body: init.body === undefined ? undefined : JSON.stringify(init.body),
  });
}
const call = (handler: TestHandler | undefined, r: Request, params: Record<string, string> = {}) =>
  handler!({ request: r, params });
const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });

const ACCOUNT = {
  cash: '100000.00',
  reserved: '0.00',
  equity: '100000.00',
  positions: [],
  season: { id: 3, startsAt: 1, endsAt: 2 },
  feeTier: 0,
  volume30d: '0.00',
  nextTierAt: '1000000.00',
};
const ORDER = {
  id: '41',
  symbol: 'PEAR',
  side: 'buy',
  type: 'limit',
  price: '182.40',
  qty: '5',
  tif: 'gtc',
  status: 'open',
};

beforeEach(() => {
  process.env.RMX_INTERNAL_SECRET = 's3cret';
  process.env.RMX_URL = 'http://rmx.test:7020';
  h.scopes = ['read:market', 'read:account', 'trade:orders'];
  h.session = null;
  h.limited = false;
  h.rlCalls = [];
  h.apiIdem.clear();
  h.siteIdem.clear();
  calls = [];
  reply = () => json([]);
  vi.stubGlobal('fetch', async (input: URL, init: RequestInit) => {
    const u: Upstream = {
      url: new URL(String(input)),
      method: init.method ?? 'GET',
      headers: new Headers(init.headers),
      body: init.body ? JSON.parse(String(init.body)) : undefined,
      signal: init.signal,
    };
    calls.push(u);
    return reply(u);
  });
});
afterEach(() => vi.unstubAllGlobals());

describe('the member forwarded upstream', () => {
  it('is the session user, never a client-supplied X-RMX-Account or X-RMX-Internal', async () => {
    h.session = { user: { id: 'u-session' } };
    reply = () => json(ACCOUNT);
    const res = await call(
      account.GET,
      req('/account', { headers: { ...COOKIE, 'x-rmx-account': 'u-victim', 'x-rmx-internal': 'guess' } }),
    );
    expect(res.status).toBe(200);
    expect(calls).toHaveLength(1);
    expect(calls[0]!.headers.get('x-rmx-account')).toBe('u-session');
    expect(calls[0]!.headers.get('x-rmx-internal')).toBe('s3cret');
    expect(calls[0]!.headers.get('cookie')).toBeNull();
    expect(calls[0]!.url.href).toBe('http://rmx.test:7020/v1/account');
  });

  it('is the key owner on an order; body account/userId and the header are dropped', async () => {
    reply = () => json(ORDER, 201);
    const res = await call(
      orders.POST,
      req('/orders', {
        method: 'POST',
        headers: { ...KEY, 'x-rmx-account': 'u-victim' },
        body: {
          symbol: 'PEAR',
          side: 'buy',
          type: 'limit',
          qty: '5',
          price: '182.40',
          tif: 'gtc',
          account: 'u-victim',
          userId: 'u-victim',
        },
      }),
    );
    expect(res.status).toBe(201);
    expect(calls[0]!.headers.get('x-rmx-account')).toBe('key-owner');
    expect(calls[0]!.body).toEqual({
      symbol: 'PEAR',
      side: 'buy',
      type: 'limit',
      qty: '5',
      price: '182.40',
      tif: 'gtc',
    });
  });

  it('is absent on anonymous market data', async () => {
    reply = () => json([]);
    const res = await call(markets.GET, req('/markets', { headers: { 'x-rmx-account': 'u-victim' } }));
    expect(res.status).toBe(200);
    expect(calls[0]!.headers.get('x-rmx-account')).toBeNull();
    expect(calls[0]!.headers.get('x-rmx-internal')).toBe('s3cret');
  });

  it('a key wins over a cookie riding along', async () => {
    h.session = { user: { id: 'u-session' } };
    h.scopes = ['read:market'];
    const res = await call(account.GET, req('/account', { headers: { ...KEY, ...COOKIE } }));
    expect(res.status).toBe(403);
    expect(calls).toHaveLength(0);
  });
});

describe('scopes and authentication', () => {
  it.each([
    [
      'POST /orders',
      () =>
        call(
          orders.POST,
          req('/orders', {
            method: 'POST',
            headers: KEY,
            body: { symbol: 'PEAR', side: 'buy', type: 'market', qty: '1', tif: 'ioc' },
          }),
        ),
    ],
    ['DELETE /orders', () => call(orders.DELETE, req('/orders?symbol=PEAR', { method: 'DELETE', headers: KEY }))],
    [
      'DELETE /orders/{id}',
      () => call(orderById.DELETE, req('/orders/41', { method: 'DELETE', headers: KEY }), { id: '41' }),
    ],
  ])('%s without trade:orders is 403 insufficient_scope', async (_name, run) => {
    h.scopes = ['read:market', 'read:account', '*', 'write:*'];
    const res = await run();
    expect(res.status).toBe(403);
    expect((await res.json()).error.code).toBe('insufficient_scope');
    expect(res.headers.get('x-accepted-scope')).toBe('trade:orders');
    expect(calls).toHaveLength(0);
  });

  it('read:account is needed for the account, and read:market for market data', async () => {
    h.scopes = ['read:market', '*'];
    expect((await call(account.GET, req('/account', { headers: KEY }))).status).toBe(403);
    expect((await call(fills.GET, req('/fills', { headers: KEY }))).status).toBe(403);
    h.scopes = ['read:account'];
    expect((await call(markets.GET, req('/markets', { headers: KEY }))).status).toBe(403);
    expect(calls).toHaveLength(0);
  });

  it('serves market data without a key or session, at the low per-address limit', async () => {
    reply = () => json({ seq: 1, ts: 1, bids: [['1.00', '2']], asks: [] });
    const res = await call(book.GET, req('/markets/PEAR/book?depth=5'), { sym: 'PEAR' });
    expect(res.status).toBe(200);
    expect(calls[0]!.url.searchParams.get('depth')).toBe('5');
    expect(h.rlCalls.at(-1)).toMatchObject({ limit: 10, windowMs: 5000, prefix: 'exchange-market' });
    expect(h.rlCalls.at(-1)!.identity).toMatch(/^ip:/);
  });

  it.each([
    ['GET /account', () => call(account.GET, req('/account'))],
    ['GET /orders', () => call(orders.GET, req('/orders'))],
    ['GET /fills', () => call(fills.GET, req('/fills'))],
    [
      'POST /orders',
      () =>
        call(
          orders.POST,
          req('/orders', {
            method: 'POST',
            body: { symbol: 'PEAR', side: 'buy', type: 'market', qty: '1', tif: 'ioc' },
          }),
        ),
    ],
    ['DELETE /orders/{id}', () => call(orderById.DELETE, req('/orders/41', { method: 'DELETE' }), { id: '41' })],
    ['POST /stream-token', () => call(streamToken.POST, req('/stream-token', { method: 'POST' }))],
    ['a cookie whose session is gone', () => call(account.GET, req('/account', { headers: COOKIE }))],
  ])('%s signed out is 401', async (_name, run) => {
    const res = await run();
    expect(res.status).toBe(401);
    expect((await res.json()).error.code).toBe('missing_key');
    expect(calls).toHaveLength(0);
  });

  it('applies the exchange per-second limits: 20/s reads, 20 per 2 s orders, keyed by key or member', async () => {
    reply = () => json(ACCOUNT);
    await call(account.GET, req('/account', { headers: KEY }));
    expect(h.rlCalls.at(-1)).toMatchObject({ identity: 'key:key_1', limit: 20, windowMs: 1000 });
    h.session = { user: { id: 'u-session' } };
    reply = () => json(ORDER, 201);
    await call(
      orders.POST,
      req('/orders', {
        method: 'POST',
        headers: COOKIE,
        body: { symbol: 'PEAR', side: 'buy', type: 'market', qty: '1', tif: 'ioc' },
      }),
    );
    expect(h.rlCalls.at(-1)).toMatchObject({
      identity: 'user:u-session',
      limit: 20,
      windowMs: 2000,
      prefix: 'exchange-trade',
    });
  });

  it('a spent limit is 429 rate_limited and never reaches the exchange', async () => {
    h.limited = true;
    const res = await call(markets.GET, req('/markets'));
    expect(res.status).toBe(429);
    expect((await res.json()).error.code).toBe('rate_limited');
    expect(calls).toHaveLength(0);
  });
});

describe('upstream answers', () => {
  it.each([
    ['insufficient_funds', 422, 'invalid_request_error'],
    ['insufficient_position', 422, 'invalid_request_error'],
    ['insufficient_margin', 422, 'invalid_request_error'],
    ['market_closed', 409, 'conflict_error'],
    ['post_only_would_cross', 409, 'conflict_error'],
    ['unknown_symbol', 404, 'not_found_error'],
    ['rate_limited', 429, 'rate_limit_error'],
  ])('passes %s (%i) through in the API envelope', async (code, status, type) => {
    reply = () => json({ error: { code, message: `refused: ${code}` } }, status);
    const res = await call(
      orders.POST,
      req('/orders', {
        method: 'POST',
        headers: KEY,
        body: { symbol: 'PEAR', side: 'sell', type: 'market', qty: '1', tif: 'ioc' },
      }),
    );
    expect(res.status).toBe(status);
    const body = await res.json();
    expect(body.error).toMatchObject({ code, message: `refused: ${code}`, type });
    expect(body.error.request_id).toMatch(/^req_/);
  });

  it.each([
    ['unreachable', () => Promise.reject(new TypeError('fetch failed'))],
    ['a 500', () => json({ error: { code: 'boom', message: 'stack trace' } }, 500)],
    ['a 502 from the proxy', () => new Response('<html>bad gateway</html>', { status: 502 })],
    ['a body off the contract', () => json({ cash: 12 })],
    ['non-JSON 200', () => new Response('ok', { status: 200 })],
  ])('is 503 exchange_unavailable when rmx-server is %s', async (_name, r) => {
    reply = r as () => Response;
    h.session = { user: { id: 'u-session' } };
    const res = await call(account.GET, req('/account', { headers: COOKIE }));
    expect(res.status).toBe(503);
    expect(res.headers.get('retry-after')).toBe('5');
    const body = await res.json();
    expect(body.error.code).toBe('exchange_unavailable');
    expect(JSON.stringify(body)).not.toContain('stack trace');
  });

  it('is 503 through a key too, and when RMX_INTERNAL_SECRET is unset (nothing is sent)', async () => {
    reply = () => Promise.reject(new TypeError('ECONNREFUSED'));
    expect((await call(markets.GET, req('/markets', { headers: KEY }))).status).toBe(503);
    calls = [];
    process.env.RMX_INTERNAL_SECRET = '';
    expect((await call(markets.GET, req('/markets'))).status).toBe(503);
    expect(calls).toHaveLength(0);
    h.session = { user: { id: 'u-session' } };
    expect((await call(streamToken.POST, req('/stream-token', { method: 'POST', headers: COOKIE }))).status).toBe(503);
  });

  it('never hangs: an upstream that accepts the connection and never answers is 503 after the timeout', async () => {
    reply = (u) =>
      new Promise((_, reject) => u.signal?.addEventListener('abort', () => reject(u.signal?.reason), { once: true }));
    const started = Date.now();
    const res = await call(markets.GET, req('/markets'));
    expect(res.status).toBe(503);
    expect((await res.json()).error.code).toBe('exchange_unavailable');
    expect(Date.now() - started).toBeLessThan(4_000);
  }, 10_000);

  it('strips fields the contract does not name (no hidden state leaks)', async () => {
    reply = () =>
      json({
        ...ACCOUNT,
        trueValue: '181.02',
        regime: 'trend',
        positions: [{ symbol: 'PEAR', qty: '1', avgPx: '1.00', last: null, unrealizedPnl: '0.00', mmInventory: 9 }],
      });
    const res = await call(account.GET, req('/account', { headers: KEY }));
    const body = await res.json();
    expect(body.trueValue).toBeUndefined();
    expect(body.regime).toBeUndefined();
    expect(body.positions[0].mmInventory).toBeUndefined();
    expect(body).toMatchObject({ feeTier: 0, volume30d: '0.00', nextTierAt: '1000000.00', season: { id: '3' } });
  });

  it('passes 204 cancels through, hides opted-out members and joins leaderboard names', async () => {
    reply = () => new Response(null, { status: 204 });
    expect(
      (await call(orderById.DELETE, req('/orders/41', { method: 'DELETE', headers: KEY }), { id: '41' })).status,
    ).toBe(204);
    expect(calls[0]!.url.pathname).toBe('/v1/orders/41');
    expect(calls[0]!.method).toBe('DELETE');
    // A member who turned leaderboards off is left out and the next one moves up.
    reply = () =>
      json([
        { rank: 1, userId: 'u-hidden', returnPct: '9.9', equity: '109900.00' },
        { rank: 2, userId: 'u-ada', returnPct: '4.2', equity: '104200.00' },
        { rank: 3, userId: 'u-gone', returnPct: 1, equity: '1.00' },
      ]);
    const board = await (await call(leaderboard.GET, req('/leaderboard'))).json();
    expect(board).toEqual([
      { rank: 1, name: 'Ada', handle: 'ada', returnPct: '4.2', equity: '104200.00' },
      { rank: 2, name: null, handle: null, returnPct: 1, equity: '1.00' },
    ]);
  });
});

describe('input checked before forwarding', () => {
  it.each([
    ['a lowercase symbol', () => call(book.GET, req('/markets/pear/book'), { sym: 'pear' })],
    ['a path-traversal symbol', () => call(book.GET, req('/markets/x/book'), { sym: '../account' })],
    ['depth 0', () => call(book.GET, req('/markets/PEAR/book?depth=0'), { sym: 'PEAR' })],
    ['an unknown interval', () => call(indexCandles.GET, req('/index/RMH20/candles?interval=2m'), { sym: 'RMH20' })],
    [
      'a non-numeric order id',
      () => call(orderById.DELETE, req('/orders/abc', { method: 'DELETE', headers: KEY }), { id: 'abc' }),
    ],
    [
      'a market order with a price',
      () =>
        call(
          orders.POST,
          req('/orders', {
            method: 'POST',
            headers: KEY,
            body: { symbol: 'PEAR', side: 'buy', type: 'market', qty: '1', price: '1.00', tif: 'ioc' },
          }),
        ),
    ],
    [
      'a limit order without a price',
      () =>
        call(
          orders.POST,
          req('/orders', {
            method: 'POST',
            headers: KEY,
            body: { symbol: 'PEAR', side: 'buy', type: 'limit', qty: '1', tif: 'gtc' },
          }),
        ),
    ],
    [
      'a negative qty',
      () =>
        call(
          orders.POST,
          req('/orders', {
            method: 'POST',
            headers: KEY,
            body: { symbol: 'PEAR', side: 'buy', type: 'market', qty: '-1', tif: 'ioc' },
          }),
        ),
    ],
    [
      'a numeric qty',
      () =>
        call(
          orders.POST,
          req('/orders', {
            method: 'POST',
            headers: KEY,
            body: { symbol: 'PEAR', side: 'buy', type: 'market', qty: 1, tif: 'ioc' },
          }),
        ),
    ],
  ])('%s is 400 and never forwarded', async (_name, run) => {
    const res = await run();
    expect(res.status).toBe(400);
    expect((await res.json()).error.code).toBe('invalid_request');
    expect(calls).toHaveLength(0);
  });

  it('forwards the RMH20 index candles path and its query', async () => {
    reply = () => json([{ t: 1, o: '1000.00', h: '1001.00', l: '999.00', c: '1000.50', v: '0' }]);
    const res = await call(indexCandles.GET, req('/index/RMH20/candles?interval=1m&limit=2'), { sym: 'RMH20' });
    expect(res.status).toBe(200);
    expect(calls[0]!.url.pathname).toBe('/v1/index/RMH20/candles');
    expect(Object.fromEntries(calls[0]!.url.searchParams)).toEqual({ interval: '1m', limit: '2' });
  });

  it.each(['1s', '5s', '15s'])('accepts and forwards the sub-minute interval %s', async (iv) => {
    reply = () => json([{ t: 1000, o: '1000.00', h: '1001.00', l: '999.00', c: '1000.50', v: '0' }]);
    const res = await call(indexCandles.GET, req(`/index/RMH20/candles?interval=${iv}`), { sym: 'RMH20' });
    expect(res.status).toBe(200);
    expect(calls[0]!.url.searchParams.get('interval')).toBe(iv);
  });
});

describe('Idempotency-Key on POST /orders', () => {
  const body = { symbol: 'PEAR', side: 'buy', type: 'limit', qty: '5', price: '182.40', tif: 'gtc' };

  it.each([
    ['a key', KEY],
    ['the session', COOKIE],
  ])('replays the first answer through %s and places the order once', async (_name, headers) => {
    h.session = { user: { id: 'u-session' } };
    reply = () => json(ORDER, 201);
    const send = () =>
      call(orders.POST, req('/orders', { method: 'POST', headers: { ...headers, 'idempotency-key': 'k1' }, body }));
    const first = await send();
    const second = await send();
    expect(first.status).toBe(201);
    expect(second.status).toBe(201);
    expect(second.headers.get('idempotency-replayed')).toBe('true');
    expect(await second.json()).toEqual(await first.json());
    expect(calls).toHaveLength(1);
    const conflict = await call(
      orders.POST,
      req('/orders', { method: 'POST', headers: { ...headers, 'idempotency-key': 'k1' }, body: { ...body, qty: '6' } }),
    );
    expect(conflict.status).toBe(409);
  });

  it('does not pin a 503 to the key', async () => {
    reply = () => Promise.reject(new TypeError('down'));
    const send = () =>
      call(orders.POST, req('/orders', { method: 'POST', headers: { ...KEY, 'idempotency-key': 'k2' }, body }));
    expect((await send()).status).toBe(503);
    reply = () => json(ORDER, 201);
    expect((await send()).status).toBe(201);
    expect(calls).toHaveLength(2);
  });
});

describe('stream tokens', () => {
  it('the route mints a token for the authenticated member that verifies for 5 minutes', async () => {
    h.session = { user: { id: 'u-session' } };
    const res = await call(
      streamToken.POST,
      req('/stream-token', { method: 'POST', headers: COOKIE, body: { userId: 'u-victim' } }),
    );
    expect(res.status).toBe(200);
    const { token, exp } = await res.json();
    const now = Date.now();
    expect(exp - Math.floor(now / 1000)).toBeGreaterThanOrEqual(299);
    expect(verifyStreamToken(token, 's3cret', now)).toBe('u-session');
    expect(calls).toHaveLength(0);
  });

  it('sets the colo claim only for members on Pro (starter) and above', async () => {
    h.session = { user: { id: 'u-session' } };
    const claims = async () => {
      const res = await call(streamToken.POST, req('/stream-token', { method: 'POST', headers: COOKIE }));
      expect(res.status).toBe(200);
      const { token } = await res.json();
      expect(verifyStreamToken(token, 's3cret')).toBe('u-session');
      return JSON.parse(Buffer.from(token.split('.')[0], 'base64url').toString()) as { colo: boolean };
    };
    for (const [tier, colo] of [
      ['free', false],
      ['starter', true],
      ['pro', true],
      ['enterprise', true],
    ] as const) {
      h.tier = tier;
      expect((await claims()).colo, tier).toBe(colo);
    }
    h.tier = 'free';
  });

  it('a key needs trade:orders as well as the tier: a read-only key never mints colo', async () => {
    const mint = async () => {
      const res = await call(streamToken.POST, req('/stream-token', { method: 'POST', headers: KEY }));
      expect(res.status).toBe(200);
      const { token } = await res.json();
      return JSON.parse(Buffer.from(token.split('.')[0], 'base64url').toString()) as { userId: string; colo: boolean };
    };
    h.tier = 'enterprise';
    h.scopes = ['read:account'];
    expect(await mint()).toMatchObject({ userId: 'key-owner', colo: false });
    h.scopes = ['read:account', 'trade:orders'];
    expect(await mint()).toMatchObject({ userId: 'key-owner', colo: true });
    h.tier = 'free';
    expect((await mint()).colo).toBe(false);
  });

  it('hasExchangeColo: free and unknown tiers get no colo; starter, pro, enterprise do', () => {
    expect(hasExchangeColo('free')).toBe(false);
    expect(hasExchangeColo('starter')).toBe(true);
    expect(hasExchangeColo('pro')).toBe(true);
    expect(hasExchangeColo('enterprise')).toBe(true);
    for (const bad of ['platinum', 'toString', '', null, undefined]) expect(hasExchangeColo(bad)).toBe(false);
  });

  it('verifies until exp and not at or after it', () => {
    const t0 = 1_800_000_000_000;
    const { token, exp } = mintStreamToken('u1', 'k', t0);
    expect(exp).toBe(1_800_000_300);
    expect(verifyStreamToken(token, 'k', t0)).toBe('u1');
    expect(verifyStreamToken(token, 'k', exp * 1000 - 1)).toBe('u1');
    expect(verifyStreamToken(token, 'k', exp * 1000)).toBeNull();
  });

  it('rejects a wrong secret, a forged payload, and malformed tokens', () => {
    const t0 = 1_800_000_000_000;
    const { token } = mintStreamToken('u1', 'k', t0);
    const [, mac] = token.split('.');
    const forged = `${Buffer.from(JSON.stringify({ userId: 'u2', exp: 1_900_000_000 })).toString('base64url')}.${mac}`;
    expect(verifyStreamToken(token, 'other', t0)).toBeNull();
    expect(verifyStreamToken(forged, 'k', t0)).toBeNull();
    for (const bad of ['', 'abc', `${token}.x`, `.${mac}`, token.slice(0, -2)])
      expect(verifyStreamToken(bad, 'k', t0)).toBeNull();
    expect(verifyStreamToken(token, '', t0)).toBeNull();
  });

  it('signs exactly base64url(payload) with HMAC-SHA256, the format rmx-server checks', async () => {
    const { createHmac } = await import('node:crypto');
    const { token } = mintStreamToken('u1', 'k', 1_800_000_000_000);
    const [payload, mac] = token.split('.');
    expect(JSON.parse(Buffer.from(payload!, 'base64url').toString())).toEqual({
      userId: 'u1',
      exp: 1_800_000_300,
      colo: false,
    });
    expect(mac).toBe(createHmac('sha256', 'k').update(payload!).digest('base64url'));
  });
});
