/**
 * The mock may only hand the UI spec shapes: every object's keys are a subset of the spec's (or, for
 * optional fields, the edge contract's), decimals are decimal strings, and stream messages are
 * `{ch, type, seq, data}`.
 */
import { describe, expect, it } from 'vitest';
import { MockExchangeSource } from '../mock-source';
import type { StreamMessage } from '../types';

const DEC = /^-?\d+(\.\d+)?$/;
const KEYS = {
  market: ['symbol', 'name', 'kind', 'sector', 'tickSize', 'qtyDecimals', 'status', 'nextChange'],
  ticker: ['symbol', 'last', 'bid', 'ask', 'bidSize', 'askSize', 'sessionOpen', 'high', 'low', 'volume', 'change', 'changePct', 'ts'],
  book: ['seq', 'ts', 'bids', 'asks'],
  delta: ['bids', 'asks'],
  trade: ['id', 'px', 'qty', 'aggressor', 'ts'],
  candle: ['t', 'o', 'h', 'l', 'c', 'v'],
  news: ['id', 'ts', 'symbols', 'headline'],
  account: [
    'cash', 'reserved', 'equity', 'positions', 'season', 'feeTier', 'volume30d', 'nextTierAt',
    'marginUsed', 'available', 'shortValue', 'maintenance', 'marginStatus', 'realizedPnl', 'borrowFees',
    'borrowRatePct', 'lastBuyIn',
  ],
  position: ['symbol', 'qty', 'side', 'avgPx', 'last', 'unrealizedPnl', 'realizedPnl', 'locked', 'buyInPx'],
  season: ['id', 'startsAt', 'endsAt'],
  order: ['id', 'clientOrderId', 'symbol', 'side', 'type', 'price', 'qty', 'filledQty', 'tif', 'postOnly', 'status', 'createdAt', 'updatedAt'],
  fill: ['id', 'orderId', 'symbol', 'side', 'px', 'qty', 'fee', 'liquidity', 'ts'],
  leaderboard: ['rank', 'userId', 'returnPct', 'equity', 'name', 'handle'],
  firm: ['id', 'name', 'instruments', 'equity', 'pnlDay', 'pnlSeason', 'volume', 'marketSharePct', 'avgSpreadBp', 'asOf'],
};

function keysWithin(obj: object, allowed: string[]) {
  const extra = Object.keys(obj).filter((k) => !allowed.includes(k));
  expect(extra, `unexpected keys ${extra.join(', ')}`).toEqual([]);
}

function decimals(obj: Record<string, unknown>, fields: string[]) {
  for (const f of fields) if (obj[f] !== null) expect(obj[f], f).toMatch(DEC);
}

describe('mock source shapes', () => {
  // a Wednesday, 11:00 New York: stocks open
  const now = Date.UTC(2026, 11, 2, 16, 0, 0);
  const src = new MockExchangeSource({ seed: 1, now: () => now });

  it('REST responses carry only spec fields', async () => {
    const markets = await src.markets();
    expect(markets).toHaveLength(23);
    for (const m of markets) keysWithin(m, KEYS.market);
    expect(markets.filter((m) => m.kind === 'crypto').every((m) => m.qtyDecimals === 4)).toBe(true);

    const t = await src.ticker('PEAR');
    keysWithin(t, KEYS.ticker);
    decimals(t as never, ['last', 'bid', 'ask', 'bidSize', 'askSize', 'high', 'low', 'volume', 'change', 'changePct']);

    const b = await src.book('PEAR');
    keysWithin(b, KEYS.book);
    expect(Number(b.bids[0][0])).toBeLessThan(Number(b.asks[0][0]));

    for (const tr of await src.trades('RMHC')) {
      keysWithin(tr, KEYS.trade);
      decimals(tr as never, ['px', 'qty']);
    }
    for (const c of [...(await src.candles('PEAR', '5m')), ...(await src.candles('RMH20', '1d'))]) {
      keysWithin(c, KEYS.candle);
      decimals(c as never, ['o', 'h', 'l', 'c', 'v']);
    }
    for (const n of await src.news()) keysWithin(n, KEYS.news);

    const a = await src.account();
    keysWithin(a, KEYS.account);
    keysWithin(a.season, KEYS.season);
    for (const p of a.positions) keysWithin(p, KEYS.position);
    decimals(a as never, ['cash', 'reserved', 'equity', 'volume30d', 'nextTierAt']);

    for (const r of await src.leaderboard()) keysWithin(r, KEYS.leaderboard);
    for (const f of await src.firms()) keysWithin(f, KEYS.firm);
  });

  it('orders and fills carry only spec fields, and errors use spec codes', async () => {
    const o = await src.placeOrder({ symbol: 'PEAR', side: 'buy', type: 'market', qty: '2', tif: 'ioc' });
    keysWithin(o, KEYS.order);
    expect(o.status).toBe('filled');
    const [f] = await src.fills();
    keysWithin(f, KEYS.fill);
    expect(f.liquidity).toBe('taker');
    await expect(src.placeOrder({ symbol: 'PEAR', side: 'buy', type: 'limit', qty: '1', price: '1.005', tif: 'gtc' })).rejects.toMatchObject({ code: 'invalid_price' });
    await expect(src.placeOrder({ symbol: 'PEAR', side: 'buy', type: 'limit', qty: '1.5', price: '1.00', tif: 'gtc' })).rejects.toMatchObject({ code: 'invalid_qty' });
    // A sell beyond the holding is a short; one too large for free cash is refused for margin.
    await expect(src.placeOrder({ symbol: 'PEAR', side: 'sell', type: 'limit', qty: '100000', price: '999.00', tif: 'gtc' })).rejects.toMatchObject({ code: 'insufficient_margin' });
    await expect(src.placeOrder({ symbol: 'PEAR', side: 'buy', type: 'limit', qty: '1', price: '9999.00', tif: 'gtc', postOnly: true })).rejects.toMatchObject({ code: 'post_only_would_cross' });
  });

  it('stream messages are {ch, type, seq, data} and book seqs are contiguous', async () => {
    const msgs: StreamMessage[] = [];
    const unsub = src.subscribe(['book:PEAR', 'trades:RMHC', 'candles:PEAR:1m', 'ticker:PEAR', 'account'], (m) => msgs.push(m));
    await Promise.resolve();
    for (let i = 0; i < 30; i++) src.tick();
    unsub();
    for (const m of msgs) keysWithin(m, ['ch', 'type', 'seq', 'data']);
    const book = msgs.filter((m) => m.ch === 'book:PEAR');
    expect(book[0].type).toBe('snapshot');
    for (let i = 1; i < book.length; i++) {
      expect(book[i].seq).toBe(book[i - 1].seq + 1);
      keysWithin(book[i].data as object, KEYS.delta);
    }
    for (const m of msgs.filter((x) => x.ch === 'candles:PEAR:1m' && x.type === 'update')) keysWithin(m.data as object, KEYS.candle);
  });

  it('refuses a market order on a closed stock session', async () => {
    // a Sunday
    const closed = new MockExchangeSource({ seed: 2, now: () => Date.UTC(2026, 11, 6, 16, 0, 0) });
    const pear = (await closed.markets()).find((m) => m.symbol === 'PEAR')!;
    expect(pear.status).toBe('closed');
    await expect(closed.placeOrder({ symbol: 'PEAR', side: 'buy', type: 'market', qty: '1', tif: 'ioc' })).rejects.toMatchObject({ code: 'market_closed' });
  });

  it('shorts: a sell beyond the holding goes negative with its collateral locked, and a cover closes it', async () => {
    const src2 = new MockExchangeSource({ seed: 2, now: () => now });
    const before = await src2.account();
    expect(before.positions.find((p) => p.symbol === 'MHRD')).toMatchObject({ side: 'short', qty: '-20' });
    expect(before.marginStatus).toBe('ok');
    const o = await src2.placeOrder({ symbol: 'PEAR', side: 'sell', type: 'market', qty: '60', tif: 'ioc' });
    expect(o.status).toBe('filled');
    const a = await src2.account();
    const pear = a.positions.find((p) => p.symbol === 'PEAR')!;
    expect(pear).toMatchObject({ side: 'short', qty: '-10' });
    expect(Number(pear.locked)).toBeGreaterThan(0);
    expect(Number(a.marginUsed)).toBeGreaterThan(Number(before.marginUsed));
    await src2.placeOrder({ symbol: 'PEAR', side: 'buy', type: 'market', qty: '10', tif: 'ioc' });
    const c = await src2.account();
    expect(c.positions.find((p) => p.symbol === 'PEAR')).toBeUndefined();
    expect(c.marginUsed).toBe(before.marginUsed);
  });
});
