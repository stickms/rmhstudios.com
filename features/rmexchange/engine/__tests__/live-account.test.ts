// @vitest-environment node
/**
 * Every account figure on screen follows live data: the marks from the tickers (a trade moves `last`, a book change
 * moves the bid and ask), and the rest from the private `account`, `orders` and `fills` channels. Each case drives
 * the store with the event that should move a figure and checks the selector the screen reads.
 */
import { describe, expect, it } from 'vitest';
import {
  selectEquity,
  selectMaintenance,
  selectMarginStatus,
  selectPositionBuyIn,
  selectPositionLast,
  selectPositionPnl,
  selectPositionPnlPct,
  selectPositionValue,
  selectShortValue,
} from '../live-account';
import { createExchangeStore, type ExchangeState } from '../store';
import type { ExchangeSource, StreamHandler } from '../source';
import type { Account, Market, Order, StreamMessage, Ticker } from '../types';

function fakeSource() {
  const subs: { channels: string[]; h: StreamHandler }[] = [];
  const source = {
    markets: async () => [{ symbol: 'PEAR' }, { symbol: 'NOVA' }, { symbol: 'MHRD' }] as Market[],
    subscribe: (channels: string[], h: StreamHandler) => {
      const entry = { channels, h };
      subs.push(entry);
      return () => subs.splice(subs.indexOf(entry), 1);
    },
  } as unknown as ExchangeSource;
  let seq = 0;
  const send = (ch: string, type: StreamMessage['type'], data: unknown) => {
    for (const s of [...subs]) if (s.channels.includes(ch)) s.h({ ch, type, seq: ++seq, data });
  };
  return { source, send };
}

const ticker = (symbol: string, last: string, bid = last, ask = last) =>
  ({ symbol, last, bid, ask, changePct: '0' }) as Ticker;

/** 10,000.00 cash; long 10 PEAR at 100.00, short 5 NOVA at 50.00 (the snapshot marked both at their averages). */
const account = (over: Partial<Account> = {}): Account =>
  ({
    cash: '10000.00',
    reserved: '0.00',
    equity: '10750.00',
    marginUsed: '375.00',
    available: '9625.00',
    shortValue: '250.00',
    maintenance: '75.00',
    marginStatus: 'ok',
    positions: [
      { symbol: 'PEAR', qty: '10', side: 'long', avgPx: '100.00', last: '100.00', unrealizedPnl: '0.00' },
      { symbol: 'NOVA', qty: '-5', side: 'short', avgPx: '50.00', last: '50.00', unrealizedPnl: '0.00', buyInPx: '1000.00' },
    ],
    ...over,
  }) as Account;

async function setup() {
  const { source, send } = fakeSource();
  const ex = createExchangeStore(source, 'PEAR');
  await ex.start();
  send('account', 'snapshot', account());
  const read = <T,>(sel: (s: ExchangeState) => T) => sel(ex.store.getState());
  return { send, read };
}

describe('live account figures', () => {
  it('equity follows a trade in any held symbol', async () => {
    const { send, read } = await setup();
    // Snapshot: 10,000 + 10 x 100 - 5 x 50.
    expect(read(selectEquity)).toBe('10750.00');
    send('ticker:PEAR', 'update', ticker('PEAR', '101.50'));
    expect(read(selectEquity)).toBe('10765.00');
    send('ticker:NOVA', 'update', ticker('NOVA', '48.00'));
    expect(read(selectEquity)).toBe('10775.00');
    // A symbol the member does not hold moves nothing.
    send('ticker:MHRD', 'update', ticker('MHRD', '400.00'));
    expect(read(selectEquity)).toBe('10775.00');
  });

  it("a position's last, value and P&L ($ and %) follow its own symbol's trades", async () => {
    const { send, read } = await setup();
    send('ticker:PEAR', 'update', ticker('PEAR', '102.00'));
    expect(read(selectPositionLast('PEAR'))).toBe('102.00');
    expect(read(selectPositionValue('PEAR'))).toBe('1020.00');
    expect(read(selectPositionPnl('PEAR'))).toBe('20.00');
    expect(read(selectPositionPnlPct('PEAR'))).toBe('2.00');
    // A short gains as the price falls.
    send('ticker:NOVA', 'update', ticker('NOVA', '45.00'));
    expect(read(selectPositionPnl('NOVA'))).toBe('25.00');
    expect(read(selectPositionPnlPct('NOVA'))).toBe('10.00');
    expect(read(selectPositionValue('NOVA'))).toBe('-225.00');
    // PEAR's figures are unchanged by NOVA's trade (same strings: its row does not re-render).
    expect(read(selectPositionPnl('PEAR'))).toBe('20.00');
  });

  it("the shorts' value, maintenance and margin status follow the book's mid", async () => {
    const { send, read } = await setup();
    expect(read(selectShortValue)).toBe('250.00');
    // The bid and ask move with no trade: the risk mark is their mid, 60.00.
    send('ticker:NOVA', 'update', ticker('NOVA', '50.00', '59.00', '61.00'));
    expect(read(selectShortValue)).toBe('300.00');
    expect(read(selectMaintenance)).toBe('90.00');
    expect(read(selectMarginStatus)).toBe('ok');
    // NOVA runs to 2,000: equity at the mid is 10,000 + 1,000 - 10,000 = 1,000 < 3,000 maintenance.
    send('ticker:NOVA', 'update', ticker('NOVA', '2000.00', '1999.00', '2001.00'));
    expect(read(selectMarginStatus)).toBe('buy_in');
  });

  it("a short's buy-in price moves with the marks", async () => {
    const { send, read } = await setup();
    send('ticker:NOVA', 'update', ticker('NOVA', '50.00'));
    // mark + (equity - maintenance) / (1.3 x 5): 50 + (10,750 - 75) / 6.5 = 1,692.30.
    expect(read(selectPositionBuyIn('NOVA'))).toBe('1692.30');
    send('ticker:PEAR', 'update', ticker('PEAR', '110.00'));
    // PEAR's gain is more equity, so a higher buy-in: 50 + 10,775 / 6.5 = 1,707.69.
    expect(read(selectPositionBuyIn('NOVA'))).toBe('1707.69');
    expect(read(selectPositionBuyIn('PEAR'))).toBeNull();
  });

  it('snaps to each account snapshot', async () => {
    const { send, read } = await setup();
    send('ticker:PEAR', 'update', ticker('PEAR', '101.00'));
    // A fill: the member sold PEAR, cash went up and the position is gone.
    send('account', 'snapshot', account({ cash: '11010.00', equity: '11010.00', positions: [], shortValue: '0.00', maintenance: '0.00', marginStatus: 'none' }));
    expect(read(selectEquity)).toBe('11010.00');
    expect(read(selectPositionPnl('PEAR'))).toBeNull();
    expect(read(selectShortValue)).toBe('0.00');
    expect(read(selectMarginStatus)).toBe('none');
  });

  it('open orders take each order update (filled quantity, then gone when filled)', async () => {
    const { send, read } = await setup();
    const order = (filledQty: string, status: Order['status']) =>
      ({ id: 'o1', symbol: 'PEAR', side: 'buy', type: 'limit', price: '99.00', qty: '10', filledQty, tif: 'gtc', status, createdAt: 1 }) as Order;
    send('orders', 'snapshot', [order('0', 'open')]);
    send('orders', 'update', [order('4', 'open')]);
    expect(read((s) => s.orders[0]?.filledQty)).toBe('4');
    send('orders', 'update', [order('10', 'filled')]);
    expect(read((s) => s.orders)).toEqual([]);
  });

  it('fills take each new fill, newest first', async () => {
    const { send, read } = await setup();
    const fill = (id: string) => ({ id, orderId: 'o1', symbol: 'PEAR', side: 'buy', px: '99.00', qty: '1', fee: '0.01', liquidity: 'maker', ts: 1 });
    send('fills', 'snapshot', [fill('f1')]);
    send('fills', 'update', [fill('f2')]);
    expect(read((s) => s.fills.map((f) => f.id))).toEqual(['f2', 'f1']);
  });
});
