/** The ticket's short preview and the positions table's short rows, rendered statically from a fixed state. */
import { describe, expect, it, vi } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Account, Market, Side, Ticker } from '@features/rmexchange/engine/types';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_key: string, o: { defaultValue: string; [k: string]: unknown }) =>
      o.defaultValue.replace(/\{\{(\w+)\}\}/g, (_m, name: string) => String(o[name])),
    i18n: { language: 'en' },
  }),
}));

const MARKET: Market = {
  symbol: 'PEAR',
  name: 'Pear Computer',
  kind: 'stock',
  sector: 'tech',
  tickSize: '0.01',
  qtyDecimals: 0,
  status: 'open',
  nextChange: null,
};
const TICKER = { symbol: 'PEAR', bid: '99.99', ask: '100.01', last: '100.00' } as Ticker;
const SEASON = { id: '1', startsAt: 0, endsAt: 1 };

function account(cash: string, positions: Account['positions'], extra: Partial<Account> = {}): Account {
  return {
    cash,
    reserved: '0.00',
    equity: cash,
    positions,
    season: SEASON,
    feeTier: 0,
    volume30d: '0.00',
    nextTierAt: '1000000.00',
    marginUsed: '0.00',
    available: cash,
    shortValue: '0.00',
    maintenance: '0.00',
    marginStatus: 'none',
    ...extra,
  };
}

const state = {
  symbol: 'PEAR',
  markets: [MARKET],
  tickers: { PEAR: TICKER } as Record<string, Ticker>,
  account: null as Account | null,
  orders: [],
  // Every list has had its first snapshot: these tests are about the loaded panels, not their loading state.
  loaded: { trades: true, candles: true, news: true, orders: true, fills: true, account: true },
};
const ticket = { side: 'sell' as Side, qty: '', price: '100.00' };

vi.mock('../context', async (orig) => {
  const actual = await orig<typeof import('../context')>();
  return {
    ...actual,
    useExchange: <T,>(sel: (s: typeof state) => T) => sel(state),
    useExchangeStore: () => ({ source: { placeOrder: vi.fn() } }),
    useMarket: () => MARKET,
    useTicket: () => ({
      ...ticket,
      setSide: () => {},
      setPrice: () => {},
      setQty: () => {},
      focusRev: 0,
      focusTicket: () => {},
    }),
  };
});

const { OrderTicket } = await import('../OrderTicket');
const { Positions } = await import('../BottomPanel');

const renderTicket = (side: Side, qty: string, acct: Account) => {
  Object.assign(ticket, { side, qty });
  state.account = acct;
  return renderToStaticMarkup(<OrderTicket />);
};

describe('order ticket', () => {
  it('a sell within the holding is a plain sell, with no margin preview', () => {
    const html = renderTicket('sell', '3', account('1000.00', [{ symbol: 'PEAR', qty: '3', avgPx: '90.00', last: '100.00', unrealizedPnl: '30.00' }]));
    expect(html).not.toContain('data-rmx-short-preview');
    expect(html).toContain('Sell 3 PEAR @ 100.00');
  });

  it('a sell beyond the holding says it opens a short and previews the margin', () => {
    const html = renderTicket('sell', '8', account('1000.00', [{ symbol: 'PEAR', qty: '3', avgPx: '90.00', last: '100.00', unrealizedPnl: '30.00' }]));
    expect(html).toContain('data-rmx-short-preview');
    expect(html).toContain('Sells your 3 and opens a short of 5.');
    // 5 x 100.00 x 50%, with 1,000.00 free.
    expect(html).toContain('250.00');
    expect(html).toContain('1,000.00');
    expect(html).toContain('Locked until covered');
    expect(html).toContain('Bought in near');
    expect(html).toContain('Sell &amp; short 8 PEAR @ 100.00');
    expect(html).not.toContain('Not enough free cash');
  });

  it('refuses up front when free cash cannot cover the margin', () => {
    const html = renderTicket('sell', '30', account('1000.00', []));
    expect(html).toContain('Opens a short of 30.');
    expect(html).toContain('Not enough free cash for this short’s margin.');
    expect(html).toMatch(/<button(?=[^>]*type="submit")(?=[^>]*disabled)[^>]*>/);
  });

  it('a buy against a short is a cover', () => {
    const html = renderTicket('buy', '5', account('1500.00', [{ symbol: 'PEAR', qty: '-5', side: 'short', avgPx: '100.00', last: '100.00', unrealizedPnl: '0.00' }]));
    expect(html).toContain('Cover 5 PEAR @ 100.00');
  });

  it('warns when the account is close to a buy-in', () => {
    const html = renderTicket('buy', '1', account('1000.00', [], { marginStatus: 'warning' }));
    expect(html).toContain('data-rmx-margin-banner');
    expect(html).toContain('Close to a buy-in.');
  });
});

describe('positions', () => {
  it('shows a short in its own style with a Cover button and its buy-in price', () => {
    state.account = account('2000.00', [
      { symbol: 'PEAR', qty: '-5', side: 'short', avgPx: '100.00', last: '98.00', unrealizedPnl: '10.00', locked: '750.00', buyInPx: '153.84' },
      { symbol: 'MHRD', qty: '2', side: 'long', avgPx: '450.00', last: '451.00', unrealizedPnl: '2.00', buyInPx: null },
    ]);
    const html = renderToStaticMarkup(<Positions />);
    expect(html).toContain('data-rmx-position="short"');
    expect(html).toContain('data-rmx-position="long"');
    expect(html).toContain('>Short<');
    // PEAR has a live ticker (last 100.00), so the buy-in follows it rather than the snapshot's 153.84:
    // equity 2,000 - 500 + 902 = 2,402, maintenance 150, so 100 + (2,402 - 150) / (1.3 x 5) = 446.46.
    expect(html).toContain('Buy-in near 446.46');
    expect(html).toContain('>Cover<');
    expect(html).toContain('>Close<');
  });
});
