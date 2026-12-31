/**
 * An exchange made up for a browser: the REST answers and the stream, in the shapes of `lib/exchange/contracts.ts`, for
 * `e2e.mjs` and for looking at both screens without the rmx-server. It records what was written to it.
 */
const SYMBOLS = ['PEAR', 'MHRD', 'ABIT', 'AMZM', 'NVY', 'BETA', 'GSAX', 'WCGO', 'MSBY', 'BOAM', 'PFZL', 'MDRN', 'JNJS', 'XMB', 'SHLF', 'KOKA', 'WALL', 'MCDG', 'TSLO', 'CHIL', 'RMHC', 'RMEME', 'HODL'];
const NOW = Date.UTC(2026, 11, 30, 15, 0, 0);
const dec = (cents) => (cents / 100).toFixed(2);

function candles(n = 160, step = 60_000) {
  let px = 18_000;
  return Array.from({ length: n }, (_, i) => {
    const o = px;
    px += Math.round(Math.sin(i / 7) * 40 + Math.cos(i / 3) * 25);
    return { t: NOW - (n - i) * step, o: dec(o), h: dec(Math.max(o, px) + 30), l: dec(Math.min(o, px) - 30), c: dec(px), v: String(100 + ((i * 37) % 400)) };
  });
}

export const account = {
  cash: '90000.00', reserved: '500.00', equity: '101200.00', feeTier: 0, volume30d: '12000.00', nextTierAt: '1000000.00',
  season: { id: '3', startsAt: NOW - 86_400_000 * 10, endsAt: NOW + 86_400_000 * 20 },
  marginUsed: '2700.00', available: '86800.00', shortValue: '1800.00', maintenance: '540.00', marginStatus: 'ok', realizedPnl: '120.50', borrowFees: '1.20', borrowRatePct: '0.02', lastBuyIn: null,
  positions: [
    { symbol: 'PEAR', qty: '10', side: 'long', avgPx: '170.00', last: '180.00', unrealizedPnl: '100.00' },
    { symbol: 'MHRD', qty: '-10', side: 'short', avgPx: '190.00', last: '180.00', unrealizedPnl: '100.00', buyInPx: '320.00' },
  ],
};

export async function fake(page, { member = true, offline = false } = {}) {
  const sent = [];
  const sockets = [];
  const orders = [{ id: '11', symbol: 'PEAR', side: 'buy', type: 'limit', price: '150.00', qty: '5', filledQty: '0', tif: 'gtc', status: 'open', createdAt: NOW - 60_000 }];
  const trades = Array.from({ length: 120 }, (_, i) => ({ id: String(5000 - i), px: dec(18_000 + ((i * 13) % 40) - 20), qty: String(1 + (i % 9)), aggressor: i % 3 ? 'buy' : 'sell', ts: NOW - i * 700 }));
  const answers = {
    '/markets': () => SYMBOLS.map((symbol) => ({ symbol, name: symbol, kind: symbol.startsWith('RM') || symbol === 'HODL' ? 'crypto' : 'stock', sector: 'tech', tickSize: '0.01', qtyDecimals: symbol.startsWith('RM') || symbol === 'HODL' ? 4 : 0, status: 'open', nextChange: symbol.startsWith('RM') || symbol === 'HODL' ? null : NOW + 3_600_000 })),
    '/news': () => [{ id: '1', ts: NOW - 5000, symbols: ['PEAR'], headline: 'Pear Computer announces a pear that is also a computer' }],
    '/account': () => account,
    '/orders': () => orders,
    '/fills': () => [{ id: '7', orderId: '6', symbol: 'PEAR', side: 'sell', px: '181.00', qty: '3', fee: '0.02', liquidity: 'taker', ts: NOW - 90_000 }],
    '/leaderboard': () => Array.from({ length: 30 }, (_, i) => ({ rank: i + 1, returnPct: String(12.5 - i), equity: dec(11_000_000 - i * 10_000), name: `Member ${i + 1}`, handle: `member${i + 1}` })),
    '/seasons/current': () => account.season,
    '/firms': () => ['Citadelle', 'Jane Road', 'Virtue', 'Two Stigma', 'Hudson Stream'].map((name, i) => ({ id: String(i), name, instruments: SYMBOLS.slice(0, 5 + i), equity: '2500000.00', pnlDay: i % 2 ? '-1200.00' : '3400.00', pnlSeason: '54000.00', volume: '9000000.00', marketSharePct: '18.5', avgSpreadBp: '4.2', asOf: NOW })),
  };
  await page.route('**/api/v1/exchange/**', async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    const path = url.pathname.replace('/api/v1/exchange', '');
    const method = request.method();
    const json = (body, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body) });
    if (offline) return json({ error: { code: 'exchange_unavailable' } }, 503);
    if (path === '/stream-token') return member ? json({ token: 't', exp: 1 }) : json({ error: { code: 'unauthorized' } }, 401);
    if (method !== 'GET') {
      sent.push({ method, path: path + url.search, body: request.postDataJSON() });
      await new Promise((done) => setTimeout(done, 400));
      if (method === 'POST') return json({ id: '99', ...request.postDataJSON(), status: 'open', createdAt: NOW });
      if (path === '/orders') return json({ cancelled: orders.length });
      return route.fulfill({ status: 204 });
    }
    if (!member && ['/account', '/orders', '/fills'].includes(path)) return json({ error: { code: 'unauthorized' } }, 401);
    if (answers[path]) return json(answers[path]());
    if (path.endsWith('/candles')) return json(candles());
    if (path.endsWith('/trades')) return json(url.searchParams.has('before') ? [] : trades);
    return json({ error: { code: 'not_found' } }, 404);
  });
  await page.routeWebSocket(/\/exchange-ws\/v1\/stream/, (ws) => {
    sockets.push(ws);
    const say = (m) => ws.send(JSON.stringify(m));
    ws.onMessage((text) => {
      const message = JSON.parse(text);
      if (message.op === 'auth') return say({ type: 'auth', ok: true });
      if (message.op !== 'subscribe') return;
      for (const ch of message.channels) {
        const [kind, symbol] = ch.split(':');
        if (kind === 'ticker') {
          const last = 18_000 + SYMBOLS.indexOf(symbol) * 111;
          say({ ch, type: 'snapshot', seq: 1, data: { symbol, last: dec(last), bid: dec(last - 2), ask: dec(last + 2), high: dec(last + 300), low: dec(last - 300), volume: '1234567', change: dec(symbol.length % 2 ? 150 : -90), changePct: symbol.length % 2 ? '0.84' : '-0.50', ts: NOW } });
        }
        if (kind === 'book')
          say({ ch, type: 'snapshot', seq: 1, data: { bids: Array.from({ length: 12 }, (_, i) => [dec(17_998 - i), String(10 + i * 7)]), asks: Array.from({ length: 12 }, (_, i) => [dec(18_002 + i), String(12 + i * 5)]) } });
      }
    });
  });
  return { sent, sockets };
}
