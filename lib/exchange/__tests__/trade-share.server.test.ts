/**
 * Trade-share cards (R10), the server half: the snapshot is priced from the authenticated member's own fills at
 * rmx-server (never from client numbers), another member's order cannot be shared, the card read follows the post's
 * visibility (deleted, expired, unreadable, locked), the share link's OG image answers only for a public post, the
 * hourly cap, and the post body takes no numbers from the client.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  calls: [] as { path: string; userId: string | null; query?: Record<string, unknown> }[],
  fills: [] as Record<string, unknown>[],
  ticker: { bid: '105.00', ask: '107.00', last: '106.00' } as Record<string, string | null>,
  row: null as Record<string, unknown> | null,
  canRead: true,
  count: 0,
}));

vi.mock('@/lib/exchange/client.server', () => {
  class ExchangeUnavailableError extends Error {}
  return {
    ExchangeUnavailableError,
    rmxRequest: vi.fn(async (call: { path: string; userId: string | null; query?: Record<string, unknown> }) => {
      h.calls.push(call);
      if (call.path === '/v1/account')
        return { ok: true, status: 200, data: { season: { id: '7', startsAt: 0, endsAt: 0 } } };
      if (call.path === '/v1/fills') {
        // Only the member named in X-RMX-Account has fills; rmx-server scopes them to that account.
        const mine = call.userId === 'me' ? h.fills : [];
        const before = call.query?.before ? BigInt(String(call.query.before)) : null;
        const page = mine.filter((f) => before === null || BigInt(f.id as string) < before).slice(0, 500);
        return { ok: true, status: 200, data: page };
      }
      if (call.path.endsWith('/ticker')) return { ok: true, status: 200, data: h.ticker };
      if (call.path.endsWith('/candles'))
        return {
          ok: true,
          status: 200,
          data: [
            { t: 60_000, o: '100', h: '100', l: '100', c: '100.00', v: '1' },
            { t: 120_000, o: '100', h: '100', l: '100', c: '110.00', v: '1' },
          ],
        };
      throw new Error(`unexpected ${call.path}`);
    }),
  };
});
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    exchangeTradeShare: {
      findUnique: vi.fn(async () => h.row),
      count: vi.fn(async () => h.count),
    },
    postUnlock: { findMany: vi.fn(async () => []) },
  },
}));
vi.mock('@/lib/feed/audience.server', () => ({ canReadThread: vi.fn(async () => h.canRead) }));

const { buildTradeSnapshot, readTradeCard, underShareCap, SHARES_PER_HOUR, tradeRefSchema } =
  await import('@/lib/exchange/trade-share.server');

/** Newest first, as rmx-server pages them. */
function setFills(
  rows: [id: number, orderId: string, side: 'buy' | 'sell', px: string, qty: string, fee: string, ts: number][],
) {
  h.fills = rows
    .map(([id, orderId, side, px, qty, fee, ts]) => ({
      id: String(id),
      orderId,
      side,
      px,
      qty,
      fee,
      ts,
      symbol: 'PEAR',
    }))
    .sort((a, b) => Number(b.id) - Number(a.id));
}

beforeEach(() => {
  h.calls = [];
  h.canRead = true;
  h.count = 0;
});

describe('buildTradeSnapshot', () => {
  it('prices a closed round trip from the member’s own fills, fees included', async () => {
    setFills([
      [1, 'b1', 'buy', '100.00', '10', '1.00', 60_000],
      [2, 's1', 'sell', '110.00', '4', '0.44', 120_000],
      [3, 's1', 'sell', '110.00', '6', '0.66', 130_000],
    ]);
    const r = await buildTradeSnapshot('me', { kind: 'closed', symbol: 'PEAR', orderId: 's1' });
    expect(r.ok).toBe(true);
    if (!r.ok) return;
    expect(r.snapshot).toMatchObject({
      seasonId: 7n,
      symbol: 'PEAR',
      status: 'closed',
      qty: 10n,
      entryPx: 10_000n,
      exitPx: 11_000n,
      pnl: 10_000n - 100n - 44n - 66n,
      chartInterval: '1m',
    });
    expect(r.snapshot.entryAt.getTime()).toBe(60_000);
    expect(r.snapshot.exitAt.getTime()).toBe(130_000);
    expect(r.snapshot.chart).toEqual([
      [60_000, 10_000],
      [120_000, 11_000],
    ]);
    // Every account call is made as the member; market data as nobody.
    for (const c of h.calls) expect(c.userId).toBe(c.path === '/v1/account' || c.path === '/v1/fills' ? 'me' : null);
  });

  it('cannot share another member’s order: it is not among the caller’s fills', async () => {
    setFills([
      [1, 'b1', 'buy', '100.00', '1', '0', 1],
      [2, 's1', 'sell', '101.00', '1', '0', 2],
    ]);
    const r = await buildTradeSnapshot('someone-else', { kind: 'closed', symbol: 'PEAR', orderId: 's1' });
    expect(r).toEqual({ ok: false, status: 404, code: 'trade_not_found' });
  });

  it('refuses a buy order id, which closes nothing', async () => {
    setFills([[1, 'b1', 'buy', '100.00', '1', '0', 1]]);
    const r = await buildTradeSnapshot('me', { kind: 'closed', symbol: 'PEAR', orderId: 'b1' });
    expect(r.ok).toBe(false);
  });

  it('values an open position at the mid', async () => {
    setFills([[1, 'b1', 'buy', '100.00', '3', '0.30', 60_000]]);
    const r = await buildTradeSnapshot('me', { kind: 'open', symbol: 'PEAR' }, 200_000);
    expect(r.ok).toBe(true);
    if (!r.ok) return;
    expect(r.snapshot.exitPx).toBe(10_600n);
    expect(r.snapshot.pnl).toBe(1_800n - 30n);
    expect(r.snapshot.exitAt.getTime()).toBe(200_000);
  });

  it('says so when there is no position', async () => {
    setFills([
      [1, 'b1', 'buy', '100.00', '1', '0', 1],
      [2, 's1', 'sell', '101.00', '1', '0', 2],
    ]);
    expect(await buildTradeSnapshot('me', { kind: 'open', symbol: 'PEAR' })).toMatchObject({ code: 'no_position' });
  });

  it('pages through more than 500 fills', async () => {
    const rows: Parameters<typeof setFills>[0] = [];
    for (let i = 1; i <= 600; i++) rows.push([i, `b${i}`, 'buy', '100.00', '1', '0', i]);
    rows.push([601, 's1', 'sell', '101.00', '600', '0', 1_000]);
    setFills(rows);
    const r = await buildTradeSnapshot('me', { kind: 'closed', symbol: 'PEAR', orderId: 's1' });
    expect(r.ok && r.snapshot.qty).toBe(600n);
    expect(h.calls.filter((c) => c.path === '/v1/fills')).toHaveLength(2);
  });

  it('refuses rather than misprice when the history is longer than it reads', async () => {
    const rows: Parameters<typeof setFills>[0] = [];
    for (let i = 1; i <= 5_001; i++) rows.push([i, `b${i}`, 'buy', '100.00', '1', '0', i]);
    setFills(rows);
    expect(await buildTradeSnapshot('me', { kind: 'open', symbol: 'PEAR' })).toMatchObject({
      ok: false,
      status: 422,
      code: 'history_unavailable',
    });
  });

  it('refuses an unknown symbol without calling the exchange', async () => {
    expect(await buildTradeSnapshot('me', { kind: 'open', symbol: 'NOPE' })).toMatchObject({ code: 'unknown_symbol' });
    expect(h.calls).toHaveLength(0);
  });
});

const baseRow = () => ({
  id: 'sh1',
  postId: 'p1',
  seasonId: 7n,
  symbol: 'PEAR',
  status: 'closed',
  qty: 10n,
  qtyDecimals: 0,
  entryPx: 10_000n,
  exitPx: 11_000n,
  entryAt: new Date(60_000),
  exitAt: new Date(120_000),
  pnl: 9_790n,
  pnlBp: 978,
  showAmount: true,
  chartInterval: '1m',
  chart: [[60_000, 10_000]],
  createdAt: new Date(0),
  post: {
    id: 'p1',
    userId: 'me',
    audience: 'PUBLIC',
    communityId: null,
    deletedAt: null,
    expiresAt: null,
    unlockPrice: null,
    isSensitive: false,
    community: null,
    user: { name: 'Ann', image: null, handle: 'ann', profile: null },
  },
});

describe('readTradeCard', () => {
  it('serves the frozen figures and who shared it, and nothing about the account', async () => {
    h.row = baseRow();
    const card = await readTradeCard({ id: 'sh1' }, null);
    expect(card).toMatchObject({
      symbol: 'PEAR',
      name: 'Pear Computer',
      entryPx: '100.00',
      exitPx: '110.00',
      pnl: '97.90',
      pnlBp: 978,
      season: '7',
      author: { name: 'Ann', handle: 'ann' },
    });
    expect(JSON.stringify(card, (_k, v) => (typeof v === 'bigint' ? v.toString() : v))).not.toMatch(
      /accountId|userId|orderId/,
    );
  });

  it('hides the RMHUSD amount, and the quantity it follows from, when the member chose the percentage only', async () => {
    h.row = { ...baseRow(), showAmount: false };
    const card = (await readTradeCard({ id: 'sh1' }, null))!;
    expect(card.pnl).toBeNull();
    // The quantity would give the amount away (qty × price move).
    expect(card.qty).toBeNull();
    expect(card.pnlBp).toBe(978);
  });

  it('answers nothing for a post the viewer may not read (deleted, blocked, audience)', async () => {
    h.row = baseRow();
    h.canRead = false;
    expect(await readTradeCard({ id: 'sh1' }, 'viewer')).toBeNull();
  });

  it('answers nothing for an expired post', async () => {
    h.row = { ...baseRow(), post: { ...baseRow().post, expiresAt: new Date(1) } };
    expect(await readTradeCard({ id: 'sh1' }, null)).toBeNull();
  });

  it('answers nothing for a paid post the viewer has not unlocked', async () => {
    h.row = { ...baseRow(), post: { ...baseRow().post, unlockPrice: 50 } };
    expect(await readTradeCard({ id: 'sh1' }, 'viewer')).toBeNull();
    expect(await readTradeCard({ id: 'sh1' }, 'me')).not.toBeNull();
  });

  it('answers nothing for a missing share', async () => {
    h.row = null;
    expect(await readTradeCard({ id: 'nope' }, null)).toBeNull();
  });
});

describe('the hourly cap', () => {
  it(`allows ${SHARES_PER_HOUR} shares an hour and no more`, async () => {
    h.count = SHARES_PER_HOUR - 1;
    expect(await underShareCap('me')).toBe(true);
    h.count = SHARES_PER_HOUR;
    expect(await underShareCap('me')).toBe(false);
  });
});

describe('the post body', () => {
  it('names a trade and carries no figures from the client', async () => {
    const parsed = tradeRefSchema.parse({
      kind: 'closed',
      symbol: 'PEAR',
      orderId: '12',
      pnl: '999999',
      pnlBp: 99999,
      userId: 'other',
    });
    expect(parsed).toEqual({ kind: 'closed', symbol: 'PEAR', orderId: '12', showAmount: true });
    expect(() => tradeRefSchema.parse({ kind: 'closed', symbol: 'PEAR' })).toThrow();
    expect(() => tradeRefSchema.parse({ kind: 'open', symbol: 'PEAR', orderId: '1' })).toThrow();
    expect(() => tradeRefSchema.parse({ kind: 'open', symbol: 'pear; drop' })).toThrow();
  });

  it('lets a post that is only a trade through the shared schema, for the server to check', async () => {
    const { createRMHarkSchema } = await import('@/lib/rmhark-schema');
    expect(createRMHarkSchema.safeParse({ content: '', trade: { kind: 'open', symbol: 'PEAR' } }).success).toBe(true);
  });
});
