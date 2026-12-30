/**
 * Sums of the TypeScript exchange screen for the Rust one to repeat (`scripts/web-rs/traces.ts`): the decimals, the
 * ticket's checks and its order, margin at live prices, the indicators, the book, tick bars, drawings and the trade card.
 * A float is said by its bits.
 */
import { BookState } from '@features/rmexchange/engine/book';
import { checkPrice, checkQty, formatCompact, formatDec, fromUnits, toUnits } from '@features/rmexchange/engine/decimal';
import { bollinger, ema, macd, rsi, sma, vwap } from '@features/rmexchange/engine/indicators';
import {
  liveEquity,
  liveMaintenance,
  liveShortValue,
  positionBuyInPx,
  positionLast,
  positionPnl,
  positionPnlPct,
  positionValue,
  selectMarginStatus,
} from '@features/rmexchange/engine/live-account';
import { EMPTY_TICK_BARS, foldTrades } from '@features/rmexchange/engine/tick-bars';
import { ticketMath } from '@features/rmexchange/engine/ticket';
import {
  TOOL_KINDS,
  hitTest,
  logicalToTime,
  parse,
  serialize,
  timeToLogical,
  type Drawing,
  type Projected,
} from '@features/rmexchange/ui/chart/drawings';
import { bpToPct, holdLabel, sparkGeometry } from '@/lib/exchange/trade-share';

function rng(seed: number) {
  let a = seed * 2654435761;
  const next = () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const int = (n: number) => Math.floor(next() * n);
  return { next, int, pick: <T>(list: readonly T[]) => list[int(list.length)]!, chance: (p: number) => next() < p };
}
type R = ReturnType<typeof rng>;

const bits = (x: number) => {
  if (Number.isNaN(x)) return 'nan';
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, x);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
};
const say = (x: unknown) => (x === null || x === undefined ? 'null' : String(x));
const money = (r: R, most = 100_000, decimals = 2) => fromUnits(r.int(most) + 1, decimals);
const odd = (r: R) =>
  r.pick(['', '0', '-1', '1.', '.5', '1.005', ' 12 ', '1e3', 'x', '00012.50', '9007199254740993', '-0.00', '0.00000001']);
const dec = (r: R) =>
  r.chance(0.2) ? odd(r) : `${r.chance(0.3) ? '-' : ''}${fromUnits(r.int(10 ** (1 + r.int(9))), r.int(6))}`;

function market(r: R) {
  const stock = r.chance(0.6);
  const qtyDecimals = stock ? 0 : r.pick([2, 4, 8]);
  return { symbol: 'PEAR', kind: stock ? 'stock' : 'crypto', tickSize: r.pick(['0.01', '0.05', '0.25']), qtyDecimals, status: 'open' };
}

function ticketAct(r: R) {
  const m = r.chance(0.95) ? market(r) : undefined;
  const qd = m?.qtyDecimals ?? 0;
  const px = r.int(50_000) + 100;
  const bid = r.chance(0.9) ? fromUnits(px, 2) : null;
  const ask = r.chance(0.9) ? fromUnits(px + r.int(20), 2) : null;
  const units = () => r.int(r.chance(0.5) ? 50 : 500_000) + 1;
  const form = {
    side: r.pick(['buy', 'sell'] as const),
    type: r.pick(['limit', 'market'] as const),
    tif: r.pick(['gtc', 'ioc', 'day'] as const),
    postOnly: r.chance(0.3),
    price: r.chance(0.5) ? '' : r.chance(0.8) ? fromUnits(px - 40 + r.int(80), 2) : odd(r),
    qty: r.chance(0.85) ? fromUnits(units(), r.chance(0.9) ? qd : qd + 1) : odd(r),
  };
  const account = r.chance(0.8)
    ? {
        equity: money(r, 20_000_000),
        shortValue: r.chance(0.6) ? money(r, 3_000_000) : undefined,
        available: r.chance(0.7) ? money(r, r.pick([1000, 5_000_000])) : undefined,
        cash: money(r, 20_000_000),
        reserved: money(r, 200_000),
      }
    : null;
  const held = r.chance(0.5) ? '0' : `${r.chance(0.4) ? '-' : ''}${fromUnits(units(), qd)}`;
  const around = { symbol: 'PEAR', market: m, bid, ask, tier: r.int(5) - (r.chance(0.05) ? 2 : 0), account, held };
  const t = ticketMath(form, around as never);
  const s = t.short;
  const out = [
    say(t.qtyCheck ? t.qtyCheck.ok : null),
    say(t.priceCheck ? t.priceCheck.ok : null),
    t.limitPx,
    say(t.crosses),
    say(t.fee),
    say(t.rate),
    say(t.heldUnits),
    say(t.opensShort),
    say(t.noMargin),
    say(t.covers),
    say(t.valid),
    ...(s
      ? [say(s.shortUnits), bits(s.required), bits(s.available), bits(s.locked), s.buyInPx === null ? 'null' : bits(s.buyInPx), say(s.enough)]
      : ['null']),
    ...(t.request
      ? [t.request.symbol, `${t.request.side} ${t.request.type}`, t.request.qty, say(t.request.price), t.request.tif, say(t.request.postOnly)]
      : ['null']),
  ];
  return [{ ticket: [form, { ...around, market: m ?? null }] }, out] as const;
}

function liveAct(r: R) {
  const symbols = ['PEAR', 'RMHC', 'MHRD', 'HODL'].slice(0, 1 + r.int(4));
  const tickers: Record<string, unknown> = {};
  for (const symbol of symbols) {
    if (r.chance(0.7)) {
      const px = r.int(60_000) + 100;
      tickers[symbol] = {
        symbol,
        last: r.chance(0.9) ? fromUnits(px, 2) : null,
        bid: r.chance(0.8) ? fromUnits(px - 3, 2) : null,
        ask: r.chance(0.8) ? fromUnits(px + r.int(9), 2) : null,
      };
    }
  }
  const positions = symbols.map((symbol, i) => {
    const d = i % 2 ? 4 : 0;
    const qty = `${r.chance(0.5) ? '-' : ''}${fromUnits(r.int(i % 2 ? 2_000_000 : 400) + 1, d)}`;
    return {
      symbol,
      qty,
      avgPx: money(r, 60_000),
      last: r.chance(0.8) ? money(r, 60_000) : null,
      unrealizedPnl: money(r),
      ...(r.chance(0.5) ? { buyInPx: money(r) } : {}),
    };
  });
  const account = {
    cash: money(r, 10_000_000),
    reserved: money(r),
    equity: money(r, 10_000_000),
    positions,
    season: { id: '1', startsAt: 0, endsAt: 1 },
    feeTier: 0,
    volume30d: '0.00',
    ...(r.chance(0.8) ? { marginStatus: 'ok' as const, shortValue: money(r), maintenance: money(r) } : {}),
  };
  const a = account as never;
  const k = tickers as never;
  const out = [
    liveEquity(a, k),
    say(liveShortValue(a, k)),
    say(liveMaintenance(a, k)),
    say(selectMarginStatus({ account: a, tickers: k } as never)?.replace('_', '')),
    ...positions.flatMap((p) => [
      say(positionLast(p as never, k)),
      positionPnl(p as never, k),
      say(positionPnlPct(p as never, k)),
      positionValue(p as never, k),
      say(positionBuyInPx(a, p as never, k)),
    ]),
  ];
  return [{ live: [JSON.stringify(account), JSON.stringify(tickers)] }, out] as const;
}

function candles(r: R, n: number) {
  let px = r.int(20_000) + 1000;
  return Array.from({ length: n }, (_, i) => {
    const o = px;
    px = Math.max(1, px + r.int(201) - 100);
    return {
      t: 1_700_000_000_000 + i * 60_000,
      o: fromUnits(o, 2),
      h: fromUnits(Math.max(o, px) + r.int(50), 2),
      l: fromUnits(Math.max(1, Math.min(o, px) - r.int(50)), 2),
      c: fromUnits(px, 2),
      v: r.chance(0.1) ? '0' : money(r, 100_000, 4),
    };
  });
}

function indicatorAct(r: R) {
  const list = candles(r, r.int(120));
  const period = 2 + r.int(30);
  const out: string[] = [];
  for (const points of [sma(list, period), ema(list, period), vwap(list), rsi(list)]) {
    out.push('-', ...points.map((p) => `${p.t}:${bits(p.value)}`));
  }
  for (const b of bollinger(list)) out.push(bits(b.upper), bits(b.middle), bits(b.lower));
  out.push('-', ...macd(list).flatMap((m) => [String(m.t), bits(m.macd), bits(m.signal), bits(m.hist)]));
  return [{ indicators: [JSON.stringify(list), period] }, out] as const;
}

function bookAct(r: R) {
  const levels = () =>
    Array.from({ length: r.int(8) }, () => [fromUnits(900 + r.int(30), 2), r.chance(0.25) ? '0' : String(r.int(90) + 1)] as [string, string]);
  const snapshot = { bids: levels(), asks: levels() };
  let seq = r.int(100);
  const book = new BookState({ seq, ts: 0, ...snapshot });
  const start = seq;
  const out: string[] = [];
  const deltas = Array.from({ length: 1 + r.int(8) }, () => {
    const at = seq + (r.chance(0.1) ? r.pick([0, 2, -1]) : 1);
    const delta = { bids: levels(), asks: levels() };
    const result = book.apply(at, delta);
    if (result === 'applied') seq = at;
    out.push(result);
    for (const side of ['bids', 'asks'] as const) out.push(...book.levels(side, 12).map(([p, q]) => `${p}x${q}`));
    return { seq: at, ...delta };
  });
  return [{ book: [start, snapshot, deltas] }, out] as const;
}

function tickBarsAct(r: R) {
  let id = 95 + r.int(10);
  const trades = Array.from({ length: r.int(80) }, (_, i) => {
    id += r.chance(0.1) ? -r.int(3) : 1;
    return { id: String(id), px: money(r, 500), qty: money(r, 100_000, r.pick([0, 4, 8])), aggressor: 'buy' as const, ts: 1000 + i };
  });
  const n = 1 + r.int(12);
  const chunk = 1 + r.int(9);
  let bars = EMPTY_TICK_BARS;
  const out: string[] = [];
  for (let i = 0; i < trades.length; i += chunk) {
    const next = foldTrades(bars, trades.slice(i, i + chunk), n);
    out.push(String(next !== bars));
    bars = next;
  }
  out.push(String(bars.inLast), say(bars.lastId), ...bars.bars.map((c) => [c.t, c.o, c.h, c.l, c.c, c.v].join(' ')));
  return [{ tickBars: [JSON.stringify(trades), n, chunk] }, out] as const;
}

function drawing(r: R, i: number): Drawing {
  const kind = r.pick(TOOL_KINDS);
  const count = kind === 'hline' || kind === 'text' ? 1 : 2;
  const points = Array.from({ length: count }, () => ({ t: 1_700_000_000_000 + r.int(1e7), p: r.int(100_000) / 100 }));
  return { id: `d${i}`, kind, points, ...(kind === 'text' ? { text: r.pick(['', 'note', 'é'.repeat(230), 'מחיר']) } : {}) };
}

function drawingsAct(r: R) {
  let raw = serialize(Array.from({ length: r.int(5) }, (_, i) => drawing(r, i)));
  // Damaged, but still JSON: what is not even that is read more leniently by the kit, which drops the broken items only.
  const damage = r.pick([['"v":1', '"v":2'], ['"trend"', '"cube"'], ['"p":', '"p":null,"q":'], ['"id":"d0"', '"id":5'], ['"points":[', '"points":1,"was":[']] as const);
  if (r.chance(0.3)) raw = raw.replace(damage[0], damage[1]);
  const out = parse(raw).flatMap((d) => [d.id, d.kind, ...d.points.flatMap((a) => [bits(a.t), bits(a.p)]), say(d.text)]);
  return [{ drawings: raw }, out] as const;
}

function timeAct(r: R) {
  let t = 1000;
  const times = Array.from({ length: r.int(12) }, () => (t += 1 + r.int(5000)));
  const at = r.int(70_000) - 5000;
  const step = r.pick([1000, 60_000, 1]);
  const logical = timeToLogical(times, at, step);
  return [{ time: [times, at, step] }, [bits(logical), bits(logicalToTime(times, logical * 0.5 + 1, step))]] as const;
}

function hitAct(r: R) {
  const pt = () => ({ x: r.int(200), y: r.int(200) });
  const items: Projected[] = Array.from({ length: r.int(5) }, (_, i) => {
    const d = drawing(r, i);
    return { drawing: d, pts: d.points.map(pt), ...(d.kind === 'fib' ? { levels: Array.from({ length: 7 }, () => r.int(200)) } : {}) };
  });
  const p = pt();
  const tol = r.pick([7, 22, 60]);
  const selected = r.chance(0.5) ? `d${r.int(3)}` : null;
  const hit = hitTest(items, p, tol, selected);
  const flat = items.map((i) => ({ id: i.drawing.id, kind: i.drawing.kind, text: i.drawing.text ?? '', pts: i.pts, levels: i.levels ?? [] }));
  return [{ hit: [flat, p, tol, selected] }, [hit ? `${hit.id}:${say(hit.handle)}` : 'null']] as const;
}

function shareAct(r: R) {
  const point = () => [1000 + r.int(100_000), r.int(50_000)] as [number, number];
  const points = Array.from({ length: r.int(20) }, point);
  const entry = point();
  const exit = point();
  const g = sparkGeometry(points, { t: entry[0], px: entry[1] }, { t: exit[0], px: exit[1] }, 320, 88);
  const line = g.d ? g.d.split(/[ML]/).join(' ').trim().split(/\s+/).map(Number) : [];
  const hold = r.int(10) === 0 ? -5000 : r.int(10 ** (4 + r.int(5)));
  const bp = r.int(20_000) - 10_000;
  const amount = `${r.chance(0.5) ? '-' : ''}${money(r, 10 ** 9)}`;
  const grouped = (s: string) => {
    const neg = s.startsWith('-');
    const [int, frac] = (neg ? s.slice(1) : s).split('.');
    return `${neg ? '−' : ''}${int!.replace(/\B(?=(\d{3})+(?!\d))/g, ',')}${frac !== undefined ? `.${frac}` : ''}`;
  };
  const out = [
    ...[...line, g.entry.x, g.entry.y, g.exit.x, g.exit.y].map(bits),
    holdLabel(hold),
    bpToPct(bp),
    grouped(amount),
    String(Number(amount)),
  ];
  return [{ share: [points, entry, exit, hold, bp, amount] }, out] as const;
}

function simple(r: R) {
  const kind = r.int(5);
  if (kind === 0) {
    const s = dec(r);
    const d = r.int(9);
    const n = toUnits(s, d);
    return [{ units: [s, d] }, n === null ? ['null'] : [String(n), fromUnits(n, d)]] as const;
  }
  if (kind === 1) {
    // Past 2^53 the screen in Rust says "–" where script prints a rounded number: no price or cash is that large.
    const s = r.chance(0.05) ? null : dec(r).replace('9007199254740993', '7');
    const d = r.int(5);
    const signed = r.chance(0.5);
    return [{ format: [s, d, signed] }, [formatDec(s, d, { signed })]] as const;
  }
  if (kind === 2) {
    const s = r.chance(0.05) ? null : r.chance(0.1) ? 'abc' : dec(r);
    return [{ compact: s }, [formatCompact(s)]] as const;
  }
  if (kind === 3) {
    const x = (r.chance(0.5) ? r.int(2_000_000) / r.pick([8, 16, 100, 1000, 3]) : r.next() * 1000) * (r.chance(0.3) ? -1 : 1);
    const d = r.int(6);
    return [{ fixed: [x, d] }, [x.toFixed(d)]] as const;
  }
  const price = dec(r);
  const tick = r.pick(['0.01', '0.05', '0.25', '0', 'x']);
  const d = r.int(5);
  const p = checkPrice(price, tick);
  const q = checkQty(price, d);
  return [{ check: [price, tick, d] }, [p.ok ? String(p.units) : 'null', q.ok ? String(q.units) : 'null']] as const;
}

export function* trace(seed: number): Generator<[unknown, unknown] | [unknown]> {
  const r = rng(seed);
  yield [{ out: [] }];
  const often = [ticketAct, ticketAct, ticketAct, ticketAct, simple, simple, simple, liveAct, liveAct, bookAct, tickBarsAct, drawingsAct, timeAct, hitAct, shareAct];
  for (let i = 0; i < 150; i++) {
    const [act, out] = i % 40 === 0 ? indicatorAct(r) : r.pick(often)(r);
    yield [act, { out: [...out] }];
  }
}
