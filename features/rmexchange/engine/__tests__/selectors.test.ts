// @vitest-environment node
/**
 * The trading screen's subscriptions re-render a component only when what it selects changes (`useExchange` is
 * zustand's `useStore`, i.e. `useSyncExternalStore` with an `Object.is` check on the selected value). These hold the
 * selectors the panels use against the updates that must not wake them.
 */
import { describe, expect, it } from 'vitest';
import { createExchangeStore, type ExchangeState } from '../store';
import type { ExchangeSource, StreamHandler } from '../source';
import type { Market, StreamMessage, Ticker } from '../types';

function fakeSource() {
  const subs: { channels: string[]; h: StreamHandler }[] = [];
  const source = {
    markets: async () => [{ symbol: 'PEAR' }, { symbol: 'NOVA' }] as Market[],
    subscribe: (channels: string[], h: StreamHandler) => {
      const entry = { channels, h };
      subs.push(entry);
      return () => subs.splice(subs.indexOf(entry), 1);
    },
  } as unknown as ExchangeSource;
  const send = (msg: StreamMessage) => {
    for (const s of [...subs]) if (s.channels.includes(msg.ch)) s.h(msg);
  };
  return { source, send };
}

const ticker = (symbol: string, last: string) => ({ symbol, last, bid: last, ask: last, changePct: '0' }) as Ticker;

/** How many times a subscriber with this selector would render while `act` runs. */
function renders<T>(store: { getState(): ExchangeState; subscribe(l: () => void): () => void }, select: (s: ExchangeState) => T, act: () => void) {
  let last = select(store.getState());
  let n = 0;
  const off = store.subscribe(() => {
    const next = select(store.getState());
    if (!Object.is(next, last)) n++;
    last = next;
  });
  act();
  off();
  return n;
}

describe('store selectors', () => {
  it("another symbol's ticker does not re-render a watchlist row or the header", async () => {
    const { source, send } = fakeSource();
    const ex = createExchangeStore(source, 'PEAR');
    await ex.start();
    send({ ch: 'ticker:PEAR', type: 'update', seq: 1, data: ticker('PEAR', '10.00') });
    const s = ex.store;
    expect(renders(s, (st) => st.tickers.PEAR, () => send({ ch: 'ticker:NOVA', type: 'update', seq: 2, data: ticker('NOVA', '5.00') }))).toBe(0);
    expect(renders(s, (st) => st.symbol === 'PEAR', () => send({ ch: 'ticker:NOVA', type: 'update', seq: 3, data: ticker('NOVA', '5.01') }))).toBe(0);
    // Its own ticker does.
    expect(renders(s, (st) => st.tickers.PEAR, () => send({ ch: 'ticker:PEAR', type: 'update', seq: 4, data: ticker('PEAR', '10.01') }))).toBe(1);
  });

  it('a book or trade update does not re-render the account panels, the chart or the symbol readers', async () => {
    const { source, send } = fakeSource();
    const ex = createExchangeStore(source, 'PEAR');
    await ex.start();
    const s = ex.store;
    const noPositions: never[] = [];
    const book = () => {
      send({ ch: 'book:PEAR', type: 'snapshot', seq: 1, data: { bids: [['9.99', '5']], asks: [['10.01', '5']] } });
      send({ ch: 'trades:PEAR', type: 'update', seq: 2, data: [{ id: 't1', px: '10.00', qty: '1', aggressor: 'buy', ts: 1 }] });
    };
    expect(renders(s, (st) => st.account?.positions ?? noPositions, book)).toBe(0);
    expect(renders(s, (st) => st.orders, book)).toBe(0);
    expect(renders(s, (st) => st.candles, book)).toBe(0);
    expect(renders(s, (st) => st.symbol, book)).toBe(0);
    expect(renders(s, (st) => st.status === 'offline', book)).toBe(0);
  });
});
