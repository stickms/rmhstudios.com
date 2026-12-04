/**
 * RMexcHange trader bots: from intents to orders (R14). Skill lives here and in the strategy's parameters, never in
 * the data: a sloppy bot oversizes, panics, chases and crosses the spread; a skilled one sizes small, rests at the
 * touch and quotes no tighter than the market. Then the hard caps (per-bot rate, open orders, position, global rate)
 * cut whatever is left. Pure.
 */
import type { NewOrder } from '@/lib/exchange/contracts';
import type { Tier, TraderSettings } from './config';
import { midOf, type Intent, type PositionView, type SymbolView } from './evaluate';
import type { Strategy } from './strategy';

/** A sliding one-minute window of sends. */
export class RateWindow {
  private sent: number[] = [];
  constructor(private readonly perMinute: () => number) {}
  count(now: number): number {
    this.sent = this.sent.filter((t) => now - t < 60_000);
    return this.sent.length;
  }
  take(now: number): boolean {
    if (this.count(now) >= this.perMinute()) return false;
    this.sent.push(now);
    return true;
  }
}

export interface MarketSpec {
  tickSize: string;
  qtyDecimals: number;
}

export interface OpenOrder {
  id: string;
  symbol: string;
  side: 'buy' | 'sell';
  price: number | null;
  /** Left to fill. */
  qty: number;
}

/**
 * The strategy as this tier runs it. Sloppy: double size, half the stop (panic selling), half the target (sells
 * winners early), crosses the spread; its liquidity quotes sit too tight. Skilled: rests entries at the touch and never
 * oversizes.
 */
export function tierStrategy(s: Strategy, tier: Tier, mustRest: boolean): Strategy {
  const style = mustRest ? 'resting_limit' : s.orderStyle;
  if (tier === 'sloppy') {
    const t = {
      ...s,
      orderPctEquity: Math.min(s.orderPctEquity * 2, 20),
      stopLossPct: s.stopLossPct / 2,
      takeProfitPct: s.takeProfitPct / 2,
      orderStyle: mustRest || s.kind === 'passive_lp' ? 'resting_limit' : 'marketable',
    } as Strategy;
    return t.kind === 'passive_lp' ? { ...t, halfSpreadBps: Math.max(1, t.halfSpreadBps * 0.6) } : t;
  }
  if (tier === 'skilled') {
    return { ...s, orderPctEquity: Math.min(s.orderPctEquity, 5), orderStyle: 'resting_limit' } as Strategy;
  }
  return { ...s, orderStyle: style } as Strategy;
}

/** Seconds until the next look: sloppy bots react late and unevenly, skilled ones on time. */
export function nextLookDelaySec(s: Strategy, tier: Tier, rnd: () => number): number {
  const [lo, hi] = tier === 'sloppy' ? [1, 3] : tier === 'average' ? [0.8, 1.4] : [0.9, 1.1];
  return s.actEverySec * (lo + (hi - lo) * rnd());
}

function decimals(tick: string): number {
  const i = tick.indexOf('.');
  return i === -1 ? 0 : tick.length - i - 1;
}

/** Round a price to the tick: down for a bid, up for an ask, so a resting quote never crosses by rounding. */
export function toTick(px: number, spec: MarketSpec, dir: 'down' | 'up'): string | null {
  const tick = Number(spec.tickSize);
  if (!(tick > 0) || !(px > 0)) return null;
  const n = dir === 'down' ? Math.floor(px / tick + 1e-9) : Math.ceil(px / tick - 1e-9);
  if (n <= 0) return null;
  return (n * tick).toFixed(decimals(spec.tickSize));
}

/** Floor a quantity to the instrument's decimals; null when nothing is left. */
export function toQty(qty: number, spec: MarketSpec): string | null {
  const f = 10 ** spec.qtyDecimals;
  const n = Math.floor(Math.abs(qty) * f + 1e-9);
  return n > 0 ? (n / f).toFixed(spec.qtyDecimals) : null;
}

export interface PlanInput {
  intents: Intent[];
  strategy: Strategy;
  tier: Tier;
  equity: number;
  /** Cash free for new buys. */
  freeCash: number;
  direction: 'long_only' | 'long_short';
  views: Map<string, SymbolView>;
  specs: Map<string, MarketSpec>;
  positions: Map<string, PositionView>;
  openOrders: OpenOrder[];
  caps: Pick<TraderSettings, 'maxOpenOrders' | 'maxPositionPct'>;
  rnd: () => number;
}

export interface Plan {
  cancels: string[];
  orders: NewOrder[];
}

/** The largest |position| the caps allow in a symbol, in units. */
function maxQty(input: PlanInput, mid: number): number {
  const pct = Math.min(input.caps.maxPositionPct, input.tier === 'sloppy' ? 100 : input.strategy.maxPositionPct);
  return ((pct / 100) * input.equity) / mid;
}

function marketable(side: 'buy' | 'sell', v: SymbolView, spec: MarketSpec, sloppy: boolean): Partial<NewOrder> | null {
  if (sloppy) return { type: 'market', tif: 'ioc' };
  const touch = side === 'buy' ? v.ask : v.bid;
  if (touch === null) return null;
  // A marketable limit a little through the touch: it takes what is there without walking the book.
  const px = toTick(side === 'buy' ? touch * 1.002 : touch * 0.998, spec, side === 'buy' ? 'up' : 'down');
  return px ? { type: 'limit', price: px, tif: 'ioc' } : null;
}

function resting(side: 'buy' | 'sell', v: SymbolView, spec: MarketSpec, mid: number): Partial<NewOrder> | null {
  // Join the touch (or the mid, when the book is one-sided), post-only so it only ever adds liquidity.
  const ref = side === 'buy' ? (v.bid ?? mid * 0.999) : (v.ask ?? mid * 1.001);
  const px = toTick(ref, spec, side === 'buy' ? 'down' : 'up');
  return px ? { type: 'limit', price: px, tif: 'gtc', postOnly: true } : null;
}

/** Turn intents into cancels and orders inside the caps. Cancels first: they free order slots and reserved cash. */
export function planOrders(input: PlanInput): Plan {
  const { strategy: s, tier } = input;
  const cancels: string[] = [];
  const orders: NewOrder[] = [];
  let open = input.openOrders.length;
  let cash = input.freeCash;
  const sloppy = tier === 'sloppy';

  const place = (o: NewOrder, notional: number) => {
    if (open >= input.caps.maxOpenOrders && o.tif === 'gtc') return;
    if (o.side === 'buy') {
      if (notional > cash) return;
      cash -= notional;
    }
    orders.push(o);
    if (o.tif === 'gtc') open++;
  };

  for (const it of input.intents) {
    const v = input.views.get(it.symbol);
    const spec = input.specs.get(it.symbol);
    if (!v || !spec) continue;
    const mid = midOf(v);
    if (mid === null) continue;
    const held = input.positions.get(it.symbol)?.qty ?? 0;
    const mine = input.openOrders.filter((o) => o.symbol === it.symbol);
    const cap = maxQty(input, mid);

    if (it.kind === 'quote') {
      // Keep a resting quote that is still on a wanted price; cancel the rest and fill the gaps.
      const want = [
        ...it.bids.map((p) => ({ side: 'buy' as const, price: toTick(p, spec, 'down') })),
        ...it.asks.map((p) => ({ side: 'sell' as const, price: toTick(p, spec, 'up') })),
      ].filter((w): w is { side: 'buy' | 'sell'; price: string } => w.price !== null);
      // A skilled maker never quotes inside the market it joins: at worst it joins the touch.
      const sane = want.filter(
        (w) =>
          tier !== 'skilled' ||
          (w.side === 'buy' ? v.bid === null || Number(w.price) <= v.bid : v.ask === null || Number(w.price) >= v.ask),
      );
      const kept = new Set<string>();
      for (const o of mine) {
        const match = sane.find(
          (w) => w.side === o.side && o.price !== null && Math.abs(Number(w.price) - o.price) < 1e-9,
        );
        if (match && !kept.has(`${match.side}:${match.price}`)) kept.add(`${match.side}:${match.price}`);
        else {
          cancels.push(o.id);
          open--;
        }
      }
      const size = Math.min((s.orderPctEquity / 100) * input.equity, cap * mid) / mid;
      for (const w of sane) {
        if (kept.has(`${w.side}:${w.price}`)) continue;
        const room = w.side === 'buy' ? cap - held : input.direction === 'long_short' ? cap + held : held;
        const q = toQty(Math.min(size, Math.max(0, room)), spec);
        if (!q) continue;
        place(
          { symbol: it.symbol, side: w.side, type: 'limit', qty: q, price: w.price, tif: 'gtc', postOnly: true },
          Number(q) * Number(w.price),
        );
      }
      continue;
    }

    // Every other intent replaces the bot's working orders in the symbol.
    for (const o of mine) {
      cancels.push(o.id);
      open--;
    }

    let side: 'buy' | 'sell';
    let qty: number;
    let urgent: boolean;
    if (it.kind === 'exit') {
      if (held === 0) continue;
      side = held > 0 ? 'sell' : 'buy';
      qty = Math.abs(held);
      // Stops and panics cross the spread; a planned exit may rest.
      urgent = sloppy || it.reason === 'stop_loss' || s.orderStyle === 'marketable';
    } else if (it.kind === 'target') {
      const delta = Math.max(input.direction === 'long_only' ? 0 : -cap, Math.min(cap, it.qty)) - held;
      if (delta === 0) continue;
      side = delta > 0 ? 'buy' : 'sell';
      qty = Math.abs(delta);
      if (side === 'sell' && input.direction === 'long_only') qty = Math.min(qty, Math.max(0, held));
      urgent = s.orderStyle === 'marketable';
    } else {
      side = it.side;
      const want = ((s.orderPctEquity / 100) * input.equity) / mid;
      const room = side === 'buy' ? cap - held : input.direction === 'long_short' ? cap + held : 0;
      qty = Math.min(want, Math.max(0, room));
      urgent = s.orderStyle === 'marketable';
    }
    const q = toQty(qty, spec);
    if (!q) continue;
    const how = urgent ? marketable(side, v, spec, sloppy) : resting(side, v, spec, mid);
    if (!how) continue;
    const px = how.price ? Number(how.price) : side === 'buy' ? (v.ask ?? mid) * 1.01 : mid;
    place({ symbol: it.symbol, side, qty: q, ...how } as NewOrder, Number(q) * px);
  }

  // Overtrading: a sloppy bot now and then throws in an unplanned small trade.
  if (sloppy && input.rnd() < 0.15) {
    const sym = s.symbols[Math.floor(input.rnd() * s.symbols.length)]!;
    const v = input.views.get(sym);
    const spec = input.specs.get(sym);
    const mid = v ? midOf(v) : null;
    const held = input.positions.get(sym)?.qty ?? 0;
    if (v && spec && mid !== null && !orders.some((o) => o.symbol === sym)) {
      const side = held > 0 && input.rnd() < 0.4 ? 'sell' : 'buy';
      const room = side === 'buy' ? maxQty(input, mid) - held : held;
      const q = toQty(Math.min((0.01 * input.equity) / mid, Math.max(0, room)), spec);
      if (q) place({ symbol: sym, side, qty: q, type: 'market', tif: 'ioc' }, Number(q) * (v.ask ?? mid) * 1.01);
    }
  }
  return { cancels, orders };
}
