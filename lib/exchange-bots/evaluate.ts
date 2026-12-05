/**
 * RMexcHange trader bots: turning a strategy and PUBLIC market data into intents (R14). Pure and deterministic given
 * `rnd`; sizing, tiers and caps are applied afterwards (`./execution`).
 *
 * The inputs are exactly what any member sees: 1-minute candles, the ticker, news headlines, and the bot's own
 * position. Nothing hidden (no true value, no firm state, no other account) reaches a strategy.
 */
import type { Strategy } from './strategy';

export interface Candle {
  t: number;
  o: number;
  h: number;
  l: number;
  c: number;
}

export interface Headline {
  id: string;
  ts: number;
  symbols: string[];
}

export interface SymbolView {
  symbol: string;
  /** 1-minute candles, oldest first. */
  candles: Candle[];
  bid: number | null;
  ask: number | null;
  last: number | null;
}

export interface PositionView {
  /** Signed: negative is a short. */
  qty: number;
  avgPx: number;
  /** When the bot opened it (epoch ms), from its own state; null when unknown. */
  openedAt: number | null;
}

export interface EvalContext {
  now: number;
  equity: number;
  /** Long-only until the account API reports margin. */
  direction: 'long_only' | 'long_short';
  views: Map<string, SymbolView>;
  positions: Map<string, PositionView>;
  news: Headline[];
  /** Headlines this bot already acted on. */
  seenNews: ReadonlySet<string>;
  rnd: () => number;
}

export type Intent =
  | { kind: 'enter'; symbol: string; side: 'buy' | 'sell'; reason: string; newsId?: string }
  | { kind: 'exit'; symbol: string; reason: string }
  /** Rebalancer: move the position to this signed quantity. */
  | { kind: 'target'; symbol: string; qty: number }
  /** Liquidity provider: rest these prices; null leaves that side empty. */
  | { kind: 'quote'; symbol: string; bids: number[]; asks: number[] };

export function midOf(v: SymbolView): number | null {
  if (v.bid !== null && v.ask !== null && v.bid > 0 && v.ask >= v.bid) return (v.bid + v.ask) / 2;
  return v.last ?? (v.candles.length ? v.candles[v.candles.length - 1]!.c : null);
}

function closes(v: SymbolView, n: number): number[] {
  return v.candles.slice(-n).map((c) => c.c);
}

function meanStd(xs: number[]): { mean: number; std: number } {
  const mean = xs.reduce((a, b) => a + b, 0) / xs.length;
  const varc = xs.reduce((a, b) => a + (b - mean) ** 2, 0) / xs.length;
  return { mean, std: Math.sqrt(varc) };
}

/** Stop-loss, take-profit and holding-period exits, common to every kind except the rebalancer and the LP. */
function riskExit(s: Strategy, p: PositionView | undefined, mid: number, now: number): string | null {
  if (!p || p.qty === 0 || p.avgPx <= 0) return null;
  const movePct = ((mid - p.avgPx) / p.avgPx) * 100 * Math.sign(p.qty);
  if (movePct <= -s.stopLossPct) return 'stop_loss';
  if (movePct >= s.takeProfitPct) return 'take_profit';
  if (p.openedAt !== null && now - p.openedAt >= s.holdingMinutes * 60_000) return 'holding_period';
  return null;
}

/** A directional signal from the kind's own rule, or null for no view. */
function signal(
  s: Strategy,
  v: SymbolView,
  ctx: EvalContext,
): { side: 'buy' | 'sell'; reason: string; newsId?: string } | null {
  const mid = midOf(v);
  if (mid === null) return null;
  switch (s.kind) {
    case 'momentum': {
      const xs = closes(v, s.lookbackMin + 1);
      if (xs.length < s.lookbackMin + 1) return null;
      const ret = (xs[xs.length - 1]! / xs[0]! - 1) * 100;
      if (ret >= s.thresholdPct) return { side: 'buy', reason: 'momentum_up' };
      if (ret <= -s.thresholdPct) return { side: 'sell', reason: 'momentum_down' };
      return null;
    }
    case 'mean_reversion': {
      const xs = closes(v, s.lookbackMin);
      if (xs.length < s.lookbackMin) return null;
      const { mean, std } = meanStd(xs);
      if (std <= 0) return null;
      const z = (mid - mean) / std;
      if (z <= -s.zEntry) return { side: 'buy', reason: 'stretched_down' };
      if (z >= s.zEntry) return { side: 'sell', reason: 'stretched_up' };
      return null;
    }
    case 'breakout': {
      const prior = v.candles.slice(-(s.lookbackMin + 1), -1);
      if (prior.length < s.lookbackMin) return null;
      const hi = Math.max(...prior.map((c) => c.h));
      const lo = Math.min(...prior.map((c) => c.l));
      if (mid > hi * (1 + s.bufferPct / 100)) return { side: 'buy', reason: 'breakout_up' };
      if (mid < lo * (1 - s.bufferPct / 100)) return { side: 'sell', reason: 'breakout_down' };
      return null;
    }
    case 'dip_buyer': {
      const prior = v.candles.slice(-s.lookbackMin);
      if (prior.length < s.lookbackMin) return null;
      const hi = Math.max(...prior.map((c) => c.h));
      if (((hi - mid) / hi) * 100 >= s.dropPct) return { side: 'buy', reason: 'dip' };
      return null;
    }
    case 'news_reactive': {
      // The newest unseen headline on this symbol inside the reaction window.
      const h = ctx.news
        .filter((n) => n.symbols.includes(v.symbol) && !ctx.seenNews.has(n.id))
        .filter((n) => ctx.now - n.ts >= 0 && ctx.now - n.ts <= s.reactWithinMin * 60_000)
        .sort((a, b) => b.ts - a.ts)[0];
      if (!h) return null;
      // The price the minute the headline landed: the last candle that opened at or before it.
      const before = [...v.candles].reverse().find((c) => c.t <= h.ts);
      if (!before) return null;
      const move = (mid / before.c - 1) * 100;
      if (Math.abs(move) < s.minMovePct) return null;
      const up = move > 0;
      const side = s.fade ? (up ? 'sell' : 'buy') : up ? 'buy' : 'sell';
      return { side, reason: s.fade ? 'news_fade' : 'news_follow', newsId: h.id };
    }
    case 'vibes':
      return ctx.rnd() < s.tradeProb ? { side: ctx.rnd() < 0.55 ? 'buy' : 'sell', reason: 'vibes' } : null;
    default:
      return null;
  }
}

/** Every intent a strategy has this look, one per symbol at most. */
export function evaluate(s: Strategy, ctx: EvalContext): Intent[] {
  const out: Intent[] = [];
  for (const sym of s.symbols) {
    const v = ctx.views.get(sym);
    if (!v) continue; // closed or no data: no view
    const mid = midOf(v);
    if (mid === null) continue;
    const p = ctx.positions.get(sym);

    if (s.kind === 'passive_lp') {
      const hs = s.halfSpreadBps / 10_000;
      const posPct = p ? ((p.qty * mid) / Math.max(ctx.equity, 1)) * 100 : 0;
      const bids: number[] = [];
      const asks: number[] = [];
      for (let i = 0; i < s.levels; i++) {
        const k = 1 + i * 0.5;
        if (posPct < s.inventoryLimitPct) bids.push(mid * (1 - hs * k));
        const canSell = (p?.qty ?? 0) > 0 || (ctx.direction === 'long_short' && posPct > -s.inventoryLimitPct);
        if (canSell) asks.push(mid * (1 + hs * k));
      }
      out.push({ kind: 'quote', symbol: sym, bids, asks });
      continue;
    }

    if (s.kind === 'rebalancer') {
      const w = s.weights[sym] ?? 0;
      const targetQty = (w * ctx.equity) / mid;
      const cur = p?.qty ?? 0;
      const band = (s.bandPct / 100) * Math.max(Math.abs(targetQty), 1e-9);
      if (Math.abs(cur - targetQty) > band) out.push({ kind: 'target', symbol: sym, qty: targetQty });
      continue;
    }

    const exit = riskExit(s, p, mid, ctx.now);
    if (exit) {
      out.push({ kind: 'exit', symbol: sym, reason: exit });
      continue;
    }
    const sig = signal(s, v, ctx);
    if (!sig) continue;
    const held = p?.qty ?? 0;
    // A signal against the position closes it; long-only never sells what it does not hold.
    if ((sig.side === 'sell' && held > 0) || (sig.side === 'buy' && held < 0)) {
      out.push({ kind: 'exit', symbol: sym, reason: sig.reason });
    } else if (sig.side === 'buy' || ctx.direction === 'long_short') {
      out.push({ kind: 'enter', symbol: sym, side: sig.side, reason: sig.reason, newsId: sig.newsId });
    }
  }
  return out;
}
