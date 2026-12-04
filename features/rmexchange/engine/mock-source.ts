/**
 * A self-contained, in-browser stand-in for rmx-server, so the trading screen is fully alive in dev before
 * the real service exists. It is NOT the simulator the spec describes (no hidden factors, regimes or
 * firms trading): a seeded random walk per instrument, a ladder of quotes around it, random prints, candles
 * built from those prints, occasional jumps with a headline, and a member account that fills against the
 * mock book. Everything it hands out is a spec shape from `types.ts`.
 *
 * Stocks follow the real session clock (`stockSession`): outside hours the quotes keep moving but nothing
 * trades and market orders are refused with `market_closed`, as the spec says.
 */
import { PRICE_DECIMALS, checkPrice, checkQty, fromUnits } from './decimal';
import { feeCents, notionalCents, tierForVolume, FEE_TIERS, type Liquidity } from './fees';
import { INDEX_SYMBOL, INSTRUMENTS, stockSession, type InstrumentInfo } from './instruments';
import type { ExchangeSource, StreamHandler } from './source';
import {
  ExchangeError,
  type Account,
  type BookSnapshot,
  type Candle,
  type CandleInterval,
  type Fill,
  type Firm,
  type LeaderboardRow,
  type Level,
  type Market,
  type NewOrderRequest,
  type NewsItem,
  type Order,
  type Season,
  type StreamMessage,
  type Ticker,
  type Trade,
} from './types';

const TICK_MS = 500;
const LEVELS = 12;
const HISTORY = 320;
const INTERVAL_MS: Record<CandleInterval, number> = {
  '1s': 1_000,
  '5s': 5_000,
  '15s': 15_000,
  '1m': 60_000,
  '5m': 300_000,
  '15m': 900_000,
  '1h': 3_600_000,
  '1d': 86_400_000,
};

/** Opening values, cents. */
const BASE: Record<string, number> = {
  PEAR: 18244, MHRD: 41102, ABIT: 14210, AMZM: 17830, NVY: 12115, BETA: 49820, GSAX: 45240, WCGO: 5418,
  MSBY: 9612, BOAM: 3844, PFZL: 2817, MDRN: 4120, JNJS: 15630, XMB: 11205, SHLF: 6611, KOKA: 6120,
  WALL: 7244, MCDG: 28410, TSLO: 24105, CHIL: 61230, RMHC: 321, RMEME: 420, HODL: 8750,
};

/** Per-tick volatility of the walk. */
function sigmaFor(i: InstrumentInfo): number {
  if (i.symbol === 'RMEME') return 0.0016;
  if (i.kind === 'crypto') return 0.0008;
  return 0.0003;
}

const HEADLINES: Record<string, [up: string, down: string]> = {
  tech: ['{name} beats on cloud revenue', '{name} recalls a flagship device'],
  banks: ['{name} raises its dividend', '{name} sets aside more for bad loans'],
  pharma: ['{name} drug trial meets its goal', '{name} drug trial fails'],
  energy: ['{name} strikes a new field', '{name} refinery outage'],
  consumer: ['{name} same-store sales jump', '{name} warns on margins'],
  auto: ['{name} deliveries top estimates', '{name} delays its new model'],
  media: ['{name} subscriber growth surprises', '{name} loses a hit series'],
  crypto: ['{name} listed on a new venue', '{name} wallet bug halts withdrawals'],
};

const FIRMS: { id: string; name: string; stocksOnly?: boolean; vol?: boolean }[] = [
  { id: 'river', name: 'RMH River Trading' },
  { id: 'citadull', name: 'Citadull Securities' },
  { id: 'jade', name: 'Jade Street', stocksOnly: true },
  { id: 'optiverse', name: 'Optiverse', vol: true },
  { id: 'bump', name: 'Bump Trading' },
];

const HANDLES = [
  'quantpanda', 'tickhunter', 'mabel', 'orderflow', 'nightowl', 'spreadsheet', 'deltazero', 'gammaray',
  'paperhands', 'diamondhodl', 'meanrevert', 'vwapper', 'lilmarket', 'bidask', 'kaz', 'momo', 'stopsign',
  'thetagang', 'fillorkill', 'sharpe3', 'lagged', 'leadlag', 'postonly', 'icebergs', 'riskoff',
];

/** mulberry32: small, seedable, good enough for a mock. */
function rng(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

interface Sym {
  info: InstrumentInfo;
  qd: number;
  value: number; // cents, float
  last: number; // cents
  prevClose: number;
  high: number;
  low: number;
  volume: number; // qty units today
  bids: Map<number, number>; // px cents -> qty units
  asks: Map<number, number>;
  bookSeq: number;
  trades: Trade[];
  candles: Partial<Record<CandleInterval, Candle[]>>;
}

interface MemberOrder extends Order {
  remaining: number; // qty units
  priceCents: number | null;
}

export class MockExchangeSource implements ExchangeSource {
  private rand: () => number;
  private syms = new Map<string, Sym>();
  private subs = new Map<string, Set<StreamHandler>>();
  private chanSeq = new Map<string, number>();
  private timer: ReturnType<typeof setInterval> | null = null;
  private nextId = 1;
  private newsItems: NewsItem[] = [];
  private indexCandles: Partial<Record<CandleInterval, Candle[]>> = {};
  private indexBase = new Map<string, number>();
  private readonly currentSeason: Season;
  private now: () => number;
  // the member
  private cash = 100_000_00;
  private volume30d = 412_350_00; // cents
  // qty units (negative = short), cost cents (negative for a short), locked = a short's collateral in cents
  private positions = new Map<string, { qty: number; cost: number; locked: number }>();
  private realized = 0; // cents
  private memberOrders: MemberOrder[] = [];
  private memberFills: Fill[] = [];

  constructor(opts: { seed?: number; now?: () => number } = {}) {
    this.rand = rng(opts.seed ?? 20261203);
    this.now = opts.now ?? Date.now;
    const t = this.now();
    const d = new Date(t);
    const start = Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), 1);
    this.currentSeason = {
      id: `${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, '0')}`,
      startsAt: start,
      endsAt: Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + 1, 1),
    };
    for (const info of INSTRUMENTS) {
      const base = BASE[info.symbol];
      const s: Sym = {
        info,
        qd: info.kind === 'crypto' ? 4 : 0,
        value: base,
        last: base,
        prevClose: Math.round(base * (1 - (this.rand() - 0.5) * 0.03)),
        high: Math.round(base * (1 + this.rand() * 0.008)),
        low: Math.round(base * (1 - this.rand() * 0.012)),
        volume: Math.round((info.kind === 'crypto' ? 4e8 : 8e5) * (0.5 + this.rand())),
        bids: new Map(),
        asks: new Map(),
        bookSeq: 1,
        trades: [],
        candles: {},
      };
      this.indexBase.set(info.symbol, base * (1 + (this.rand() - 0.5) * 0.02));
      this.requote(s, true);
      this.syms.set(info.symbol, s);
    }
    // a little history for the member
    this.positions.set('PEAR', { qty: 50, cost: 50 * 18010, locked: 0 });
    this.positions.set('RMHC', { qty: 2500_0000, cost: Math.round(2500 * 309), locked: 0 });
    this.cash -= 50 * 18010 + 2500 * 309;
    // and one short, so the short styling has something to show: 20 shares sold at the opening price
    const mh = this.syms.get('MHRD');
    if (mh) {
      const proceeds = 20 * mh.last;
      this.positions.set('MHRD', { qty: -20, cost: -proceeds, locked: Math.ceil(proceeds * 1.5) });
      this.cash += proceeds;
    }
    for (let k = 0; k < 8; k++) this.jump(this.pick(), t - (8 - k) * 7 * 60_000, true);
    for (const s of this.syms.values()) for (let k = 0; k < 40; k++) this.print(s, t - (40 - k) * 3000, true);
  }

  // ── REST ────────────────────────────────────────────────────────────────

  async markets(): Promise<Market[]> {
    const sess = stockSession(this.now());
    return INSTRUMENTS.map((i) => ({
      symbol: i.symbol,
      name: i.name,
      kind: i.kind,
      sector: i.sector,
      tickSize: '0.01',
      qtyDecimals: i.kind === 'crypto' ? 4 : 0,
      status: i.kind === 'crypto' || sess.open ? 'open' : 'closed',
      nextChange: i.kind === 'crypto' ? null : sess.nextChange,
    }));
  }

  async ticker(symbol: string): Promise<Ticker> {
    return this.tickerOf(this.sym(symbol));
  }

  async book(symbol: string, depth = 20): Promise<BookSnapshot> {
    return this.snapshotOf(this.sym(symbol), depth);
  }

  async trades(symbol: string, limit = 100, before?: string): Promise<Trade[]> {
    const all = this.sym(symbol).trades;
    return (before ? all.filter((t) => Number(t.id) < Number(before)) : all).slice(0, limit);
  }

  async candles(symbol: string, interval: CandleInterval, limit = HISTORY): Promise<Candle[]> {
    const series = symbol === INDEX_SYMBOL ? this.indexSeries(interval) : this.series(this.sym(symbol), interval);
    return series.slice(-limit);
  }

  async news(opts: { symbol?: string; limit?: number } = {}): Promise<NewsItem[]> {
    const items = opts.symbol ? this.newsItems.filter((n) => n.symbols.includes(opts.symbol!)) : this.newsItems;
    return items.slice(0, opts.limit ?? 50);
  }

  async account(): Promise<Account> {
    return this.accountOf();
  }

  async orders(opts: { status?: 'open' | 'all'; symbol?: string } = {}): Promise<Order[]> {
    return this.memberOrders
      .filter((o) => (opts.status === 'all' || o.status === 'open') && (!opts.symbol || o.symbol === opts.symbol))
      .map(publicOrder);
  }

  async fills(opts: { symbol?: string; limit?: number } = {}): Promise<Fill[]> {
    return this.memberFills.filter((f) => !opts.symbol || f.symbol === opts.symbol).slice(0, opts.limit ?? 100);
  }

  async season(): Promise<Season> {
    return this.currentSeason;
  }

  async leaderboard(): Promise<LeaderboardRow[]> {
    const r = rng(7);
    const rows = HANDLES.map((handle, k) => {
      const ret = 18 - k * 1.1 - r() * 0.9;
      return {
        rank: k + 1,
        returnPct: ret.toFixed(2),
        equity: fromUnits(Math.round(100_000_00 * (1 + ret / 100)), PRICE_DECIMALS),
        name: handle.charAt(0).toUpperCase() + handle.slice(1),
        handle,
      };
    });
    return rows;
  }

  async firms(): Promise<Firm[]> {
    const t = this.now();
    const r = rng(Math.floor(t / 900_000)); // changes once per 15 minutes, like the delayed feed
    const shares = [31, 27, 14, 11, 17];
    return FIRMS.map((f, k) => {
      const instruments = f.stocksOnly
        ? INSTRUMENTS.filter((i) => i.kind === 'stock').map((i) => i.symbol)
        : f.vol
          ? ['RMHC', 'RMEME', 'HODL', 'NVY', 'TSLO', 'BETA', 'MDRN', 'CHIL', 'AMZM']
          : INSTRUMENTS.map((i) => i.symbol);
      const startEquity = 25_000_000_00 + instruments.length * 1_000_000_00;
      const season = Math.round(startEquity * ((r() - 0.3) * 0.03));
      const day = Math.round(season * (r() - 0.4) * 0.2);
      return {
        id: f.id,
        name: f.name,
        instruments,
        equity: fromUnits(startEquity + season, PRICE_DECIMALS),
        pnlDay: fromUnits(day, PRICE_DECIMALS),
        pnlSeason: fromUnits(season, PRICE_DECIMALS),
        volume: fromUnits(Math.round((2 + r() * 6) * 1e10), PRICE_DECIMALS),
        marketSharePct: shares[k].toFixed(1),
        avgSpreadBp: [2.1, 28.4, 9.6, 14.2, 7.8][k].toFixed(1),
        asOf: t - 15 * 60_000,
      };
    });
  }

  async placeOrder(req: NewOrderRequest): Promise<Order> {
    const s = this.syms.get(req.symbol);
    if (!s) throw new ExchangeError('unknown_symbol');
    const q = checkQty(req.qty, s.qd);
    if (!q.ok) throw new ExchangeError('invalid_qty');
    let priceCents: number | null = null;
    if (req.type === 'limit') {
      const p = checkPrice(req.price ?? '', '0.01');
      if (!p.ok) throw new ExchangeError('invalid_price');
      priceCents = p.units;
    }
    const open = this.isOpen(s);
    if (req.type === 'market' && !open) throw new ExchangeError('market_closed');
    const bestAsk = best(s.asks, 'asks');
    const bestBid = best(s.bids, 'bids');
    const crosses =
      req.type === 'market' ||
      (req.side === 'buy' ? bestAsk !== null && priceCents! >= bestAsk : bestBid !== null && priceCents! <= bestBid);
    if (req.postOnly && crosses) throw new ExchangeError('post_only_would_cross');
    // funds / position check
    if (req.side === 'buy') {
      const px = priceCents ?? Math.round((bestAsk ?? s.last) * 1.05);
      const need = Number(notionalCents(px, q.units, s.qd));
      if (need > this.freeCash() + this.coverable(s.info.symbol, q.units)) throw new ExchangeError('insufficient_funds');
    } else {
      // Beyond the free long, a short: 50% of its value at the better of limit and bid, from free cash.
      const held = this.positions.get(s.info.symbol)?.qty ?? 0;
      const shortUnits = q.units - Math.max(0, held - this.reservedQty(s.info.symbol));
      if (shortUnits > 0) {
        const px = Math.max(priceCents ?? 0, bestBid ?? 0);
        const need = Math.ceil(Number(notionalCents(px, shortUnits, s.qd)) / 2);
        if (need > this.freeCash()) throw new ExchangeError('insufficient_margin');
      }
    }
    const t = this.now();
    const order: MemberOrder = {
      id: String(this.nextId++),
      clientOrderId: req.clientOrderId ?? null,
      symbol: req.symbol,
      side: req.side,
      type: req.type,
      price: priceCents === null ? null : fromUnits(priceCents, PRICE_DECIMALS),
      qty: req.qty,
      filledQty: fromUnits(0, s.qd),
      tif: req.tif,
      postOnly: Boolean(req.postOnly),
      status: 'open',
      createdAt: t,
      updatedAt: t,
      remaining: q.units,
      priceCents,
    };
    this.memberOrders.unshift(order);
    if (crosses && open) {
      const px = req.side === 'buy' ? bestAsk : bestBid;
      if (px !== null) this.fill(s, order, px, order.remaining, 'taker');
    }
    if (order.status === 'open' && (req.type === 'market' || req.tif === 'ioc')) order.status = 'cancelled';
    this.emitMember(order);
    return publicOrder(order);
  }

  async cancelOrder(id: string): Promise<void> {
    const o = this.memberOrders.find((x) => x.id === id && x.status === 'open');
    if (!o) throw new ExchangeError('not_found');
    o.status = 'cancelled';
    o.updatedAt = this.now();
    this.emitMember(o);
  }

  async cancelAll(symbol?: string): Promise<{ cancelled: number }> {
    let cancelled = 0;
    for (const o of this.memberOrders) {
      if (o.status !== 'open' || (symbol && o.symbol !== symbol)) continue;
      o.status = 'cancelled';
      o.updatedAt = this.now();
      cancelled++;
      this.emitMember(o);
    }
    return { cancelled };
  }

  // ── stream ──────────────────────────────────────────────────────────────

  subscribe(channels: string[], onMessage: StreamHandler): () => void {
    for (const ch of channels) {
      let set = this.subs.get(ch);
      if (!set) this.subs.set(ch, (set = new Set()));
      set.add(onMessage);
      queueMicrotask(() => {
        if (!this.subs.get(ch)?.has(onMessage)) return;
        const snap = this.snapshotFor(ch);
        if (snap) onMessage(snap);
      });
    }
    if (!this.timer && typeof setInterval !== 'undefined') this.timer = setInterval(() => this.tick(), TICK_MS);
    return () => {
      for (const ch of channels) this.subs.get(ch)?.delete(onMessage);
      if (![...this.subs.values()].some((s) => s.size) && this.timer) {
        clearInterval(this.timer);
        this.timer = null;
      }
    };
  }

  /** Advance the simulation one step (the timer calls this; tests may too). */
  tick(): void {
    const t = this.now();
    for (const s of this.syms.values()) {
      const z = gauss(this.rand);
      s.value = Math.max(5, s.value * (1 + sigmaFor(s.info) * z));
      if (this.rand() < 1 / 2400) this.jump(s, t, false);
      this.requote(s, false);
      if (this.isOpen(s) && this.rand() < (s.info.kind === 'crypto' ? 0.55 : 0.4)) this.print(s, t, false);
      this.matchMember(s);
      if (this.rand() < 0.5 || s.info.symbol === 'PEAR') this.emit(`ticker:${s.info.symbol}`, 'update', this.tickerOf(s));
    }
    this.emitIndex(t);
  }

  // ── internals ───────────────────────────────────────────────────────────

  private sym(symbol: string): Sym {
    const s = this.syms.get(symbol);
    if (!s) throw new ExchangeError('unknown_symbol');
    return s;
  }

  private pick(): Sym {
    return [...this.syms.values()][Math.floor(this.rand() * this.syms.size)];
  }

  private isOpen(s: Sym): boolean {
    return s.info.kind === 'crypto' || stockSession(this.now()).open;
  }

  private nextSeq(ch: string): number {
    const n = (this.chanSeq.get(ch) ?? 0) + 1;
    this.chanSeq.set(ch, n);
    return n;
  }

  private emit(ch: string, type: StreamMessage['type'], data: unknown, seq = this.nextSeq(ch)) {
    const set = this.subs.get(ch);
    if (!set?.size) return;
    const msg: StreamMessage = { ch, type, seq, data };
    for (const h of set) h(msg);
  }

  private snapshotFor(ch: string): StreamMessage | null {
    const [kind, symbol, interval] = ch.split(':');
    const s = symbol ? this.syms.get(symbol) : undefined;
    const seq = this.chanSeq.get(ch) ?? 0;
    switch (kind) {
      case 'ticker':
        return s ? { ch, type: 'snapshot', seq, data: this.tickerOf(s) } : null;
      case 'book':
        return s ? { ch, type: 'snapshot', seq: s.bookSeq, data: this.snapshotOf(s, 20) } : null;
      case 'trades':
        return s ? { ch, type: 'snapshot', seq, data: s.trades.slice(0, 50) } : null;
      case 'candles': {
        const iv = interval as CandleInterval;
        if (!(iv in INTERVAL_MS)) return null;
        const series = symbol === INDEX_SYMBOL ? this.indexSeries(iv) : s ? this.series(s, iv) : null;
        return series ? { ch, type: 'snapshot', seq, data: series.slice(-HISTORY) } : null;
      }
      case 'news':
        return { ch, type: 'snapshot', seq, data: this.newsItems.slice(0, 50) };
      case 'orders':
        return { ch, type: 'snapshot', seq, data: this.memberOrders.filter((o) => o.status === 'open').map(publicOrder) };
      case 'fills':
        return { ch, type: 'snapshot', seq, data: this.memberFills.slice(0, 100) };
      case 'account':
        return { ch, type: 'snapshot', seq, data: this.accountOf() };
      default:
        return null;
    }
  }

  private tickerOf(s: Sym): Ticker {
    const bid = best(s.bids, 'bids');
    const ask = best(s.asks, 'asks');
    const change = s.last - s.prevClose;
    return {
      symbol: s.info.symbol,
      last: fromUnits(s.last, PRICE_DECIMALS),
      bid: bid === null ? null : fromUnits(bid, PRICE_DECIMALS),
      ask: ask === null ? null : fromUnits(ask, PRICE_DECIMALS),
      bidSize: bid === null ? null : fromUnits(s.bids.get(bid)!, s.qd),
      askSize: ask === null ? null : fromUnits(s.asks.get(ask)!, s.qd),
      sessionOpen: this.isOpen(s),
      high: fromUnits(s.high, PRICE_DECIMALS),
      low: fromUnits(s.low, PRICE_DECIMALS),
      volume: fromUnits(s.volume, s.qd),
      change: fromUnits(change, PRICE_DECIMALS),
      changePct: ((change / s.prevClose) * 100).toFixed(2),
      ts: this.now(),
    };
  }

  private snapshotOf(s: Sym, depth: number): BookSnapshot {
    const side = (m: Map<number, number>, dir: 'bids' | 'asks'): Level[] =>
      [...m]
        .sort((a, b) => (dir === 'bids' ? b[0] - a[0] : a[0] - b[0]))
        .slice(0, depth)
        .map(([px, q]) => [fromUnits(px, PRICE_DECIMALS), fromUnits(q, s.qd)]);
    return { seq: s.bookSeq, ts: this.now(), bids: side(s.bids, 'bids'), asks: side(s.asks, 'asks') };
  }

  /** Rebuild the ladder around the value, keeping most sizes, and emit the changed levels as one delta. */
  private requote(s: Sym, initial: boolean) {
    const mid = s.value;
    const half = Math.max(1, Math.round(mid * (s.info.kind === 'crypto' ? 0.0004 : 0.00008)));
    const bestBid = Math.max(1, Math.round(mid) - half);
    const bestAsk = Math.round(mid) + half;
    const lot = s.info.kind === 'crypto' ? 10_000 : 1;
    const size = () => {
      const base = s.info.kind === 'crypto' ? 5 + this.rand() * 400 : 20 + this.rand() * 1800;
      return Math.max(1, Math.round(base)) * lot;
    };
    const build = (prev: Map<number, number>, start: number, dir: 1 | -1) => {
      const next = new Map<number, number>();
      for (let k = 0; k < LEVELS; k++) {
        const px = start + dir * (k < 4 ? k : 4 + (k - 4) * 2);
        if (px <= 0) break;
        const old = prev.get(px);
        next.set(px, old !== undefined && this.rand() < 0.85 ? old : size() * (k > 6 ? 2 : 1));
      }
      return next;
    };
    const bids = build(s.bids, bestBid, -1);
    const asks = build(s.asks, bestAsk, 1);
    if (!initial) {
      const delta = { bids: diff(s.bids, bids, s.qd), asks: diff(s.asks, asks, s.qd) };
      if (delta.bids.length || delta.asks.length) {
        s.bookSeq++;
        s.bids = bids;
        s.asks = asks;
        this.emit(`book:${s.info.symbol}`, 'update', delta, s.bookSeq);
        return;
      }
    }
    s.bids = bids;
    s.asks = asks;
  }

  /** A background print at the touch. */
  private print(s: Sym, t: number, quiet: boolean) {
    const aggressor = this.rand() < 0.5 ? 'buy' : 'sell';
    const px = (aggressor === 'buy' ? best(s.asks, 'asks') : best(s.bids, 'bids')) ?? Math.round(s.value);
    const lot = s.info.kind === 'crypto' ? 10_000 : 1;
    const qty = Math.max(1, Math.round((s.info.kind === 'crypto' ? 1 + this.rand() * 80 : 1 + this.rand() * 300) * (this.rand() < 0.1 ? 8 : 1))) * lot;
    const trade: Trade = {
      id: String(this.nextId++),
      px: fromUnits(px, PRICE_DECIMALS),
      qty: fromUnits(qty, s.qd),
      aggressor,
      ts: t,
    };
    s.last = px;
    s.high = Math.max(s.high, px);
    s.low = Math.min(s.low, px);
    s.volume += qty;
    s.trades.unshift(trade);
    if (s.trades.length > 200) s.trades.length = 200;
    for (const iv of Object.keys(s.candles) as CandleInterval[]) {
      const bar = bump(s.candles[iv]!, iv, t, px, qty, s.qd);
      if (!quiet) this.emit(`candles:${s.info.symbol}:${iv}`, 'update', bar);
    }
    if (!quiet) this.emit(`trades:${s.info.symbol}`, 'update', [trade]);
  }

  private jump(s: Sym, t: number, quiet: boolean) {
    const up = this.rand() < 0.5;
    s.value *= 1 + (up ? 1 : -1) * (0.01 + this.rand() * 0.03);
    if (quiet) {
      // seeded history: the jump is in the past, so the tape has already caught up
      s.last = Math.round(s.value);
      s.high = Math.max(s.high, s.last);
      s.low = Math.min(s.low, s.last);
      this.requote(s, true);
    }
    const [u, d] = HEADLINES[s.info.sector];
    const item: NewsItem = {
      id: String(this.nextId++),
      ts: t,
      symbols: [s.info.symbol],
      headline: (up ? u : d).replace('{name}', s.info.name),
    };
    this.newsItems.unshift(item);
    if (this.newsItems.length > 100) this.newsItems.length = 100;
    if (!quiet) this.emit('news', 'update', [item]);
  }

  /** History for one interval: a backwards walk ending at the current last, generated once. */
  private series(s: Sym, iv: CandleInterval): Candle[] {
    const have = s.candles[iv];
    if (have) return have;
    const r = rng(hash(s.info.symbol + iv));
    const ms = INTERVAL_MS[iv];
    const now = this.now();
    const end = Math.floor(now / ms) * ms;
    const step = sigmaFor(s.info) * Math.sqrt(ms / TICK_MS) * 0.3;
    const lot = s.info.kind === 'crypto' ? 10_000 : 1;
    const out: Candle[] = [];
    let close = s.last;
    for (let k = 0; k < HISTORY; k++) {
      const t = end - k * ms;
      const open = Math.max(1, Math.round(close * (1 + step * gauss(r))));
      const hi = Math.max(open, close) + Math.round(Math.abs(gauss(r)) * close * step * 0.5);
      const lo = Math.max(1, Math.min(open, close) - Math.round(Math.abs(gauss(r)) * close * step * 0.5));
      const v = Math.round((s.info.kind === 'crypto' ? 200 : 2000) * (ms / 60_000) ** 0.8 * (0.4 + r())) * lot;
      out.push(candle(t, open, hi, lo, close, v, s.qd));
      close = open;
    }
    out.reverse();
    s.candles[iv] = out;
    return out;
  }

  private indexValue(): number {
    let sum = 0;
    let n = 0;
    for (const s of this.syms.values()) {
      if (s.info.kind !== 'stock') continue;
      sum += s.last / this.indexBase.get(s.info.symbol)!;
      n++;
    }
    return Math.round((sum / n) * 1000 * 100);
  }

  private indexSeries(iv: CandleInterval): Candle[] {
    const have = this.indexCandles[iv];
    if (have) return have;
    const r = rng(hash(INDEX_SYMBOL + iv));
    const ms = INTERVAL_MS[iv];
    const end = Math.floor(this.now() / ms) * ms;
    const step = 0.00004 * Math.sqrt(ms / TICK_MS);
    const out: Candle[] = [];
    let close = this.indexValue();
    for (let k = 0; k < HISTORY; k++) {
      const open = Math.round(close * (1 + step * gauss(r)));
      const hi = Math.max(open, close) + Math.round(Math.abs(gauss(r)) * close * step * 0.4);
      const lo = Math.min(open, close) - Math.round(Math.abs(gauss(r)) * close * step * 0.4);
      out.push(candle(end - k * ms, open, hi, lo, close, 0, 0));
      close = open;
    }
    out.reverse();
    this.indexCandles[iv] = out;
    return out;
  }

  private emitIndex(t: number) {
    const v = this.indexValue();
    for (const iv of Object.keys(this.indexCandles) as CandleInterval[]) {
      const bar = bump(this.indexCandles[iv]!, iv, t, v, 0, 0);
      this.emit(`candles:${INDEX_SYMBOL}:${iv}`, 'update', bar);
    }
  }

  // ── the member's account ────────────────────────────────────────────────

  private reservedCash(): number {
    let r = 0;
    for (const o of this.memberOrders) {
      if (o.status !== 'open' || o.side !== 'buy' || o.priceCents === null) continue;
      r += Number(notionalCents(o.priceCents, o.remaining, this.syms.get(o.symbol)!.qd));
    }
    return r;
  }

  /** Cash not held by open buys nor locked as short collateral. */
  private freeCash(): number {
    let locked = 0;
    for (const p of this.positions.values()) locked += p.locked;
    return this.cash - this.reservedCash() - locked;
  }

  /** The collateral a cover of `units` may spend. */
  private coverable(symbol: string, units: number): number {
    const p = this.positions.get(symbol);
    if (!p || p.qty >= 0) return 0;
    return Math.floor((p.locked * Math.min(units, -p.qty)) / -p.qty);
  }

  private reservedQty(symbol: string): number {
    return this.memberOrders
      .filter((o) => o.status === 'open' && o.side === 'sell' && o.symbol === symbol)
      .reduce((a, o) => a + o.remaining, 0);
  }

  private matchMember(s: Sym) {
    if (!this.isOpen(s)) return;
    const bid = best(s.bids, 'bids');
    const ask = best(s.asks, 'asks');
    for (const o of this.memberOrders) {
      if (o.status !== 'open' || o.symbol !== s.info.symbol || o.priceCents === null) continue;
      const hit = o.side === 'buy' ? ask !== null && ask <= o.priceCents : bid !== null && bid >= o.priceCents;
      if (!hit || this.rand() < 0.5) continue;
      this.fill(s, o, o.priceCents, o.remaining, 'maker');
      this.emitMember(o);
    }
  }

  private fill(s: Sym, o: MemberOrder, px: number, qty: number, liquidity: Liquidity) {
    const tier = tierForVolume(this.volume30d / 100);
    const fee = Number(feeCents(s.info.kind, tier, liquidity, px, qty, s.qd));
    const notional = notionalCents(px, qty, s.qd);
    const pos = this.positions.get(s.info.symbol) ?? { qty: 0, cost: 0, locked: 0 };
    const d = o.side === 'buy' ? qty : -qty;
    if (o.side === 'buy') {
      this.cash -= Number(notional) + fee;
    } else {
      // a seller's credit rounds down
      this.cash += Math.floor((px * qty) / 10 ** s.qd) - fee;
    }
    // Close against the holding first (realizing P&L at its average), then open the rest the other way.
    const close = pos.qty !== 0 && pos.qty > 0 !== d > 0 ? Math.min(Math.abs(d), Math.abs(pos.qty)) : 0;
    if (close) {
      const basis = Math.round((pos.cost * close) / Math.abs(pos.qty));
      this.realized += Math.round((px * close * Math.sign(pos.qty)) / 10 ** s.qd) - basis;
      if (pos.qty < 0) pos.locked -= Math.round((pos.locked * close) / -pos.qty);
      pos.cost -= basis;
      pos.qty += Math.sign(d) * close;
    }
    const open = d - Math.sign(d) * close;
    if (open) {
      const value = Math.round((px * open) / 10 ** s.qd);
      pos.cost += value;
      pos.qty += open;
      if (open < 0) pos.locked += Math.ceil(-value * 1.5);
    }
    if (pos.qty !== 0) this.positions.set(s.info.symbol, pos);
    else this.positions.delete(s.info.symbol);
    this.volume30d += Number(notional);
    o.remaining -= qty;
    const filled = (checkQty(o.qty, s.qd) as { units: number }).units - o.remaining;
    o.filledQty = fromUnits(filled, s.qd);
    if (o.remaining <= 0) o.status = 'filled';
    o.updatedAt = this.now();
    const f: Fill = {
      id: String(this.nextId++),
      orderId: o.id,
      symbol: o.symbol,
      side: o.side,
      px: fromUnits(px, PRICE_DECIMALS),
      qty: fromUnits(qty, s.qd),
      fee: fromUnits(fee, PRICE_DECIMALS),
      liquidity,
      ts: this.now(),
    };
    this.memberFills.unshift(f);
    s.last = px;
    this.emit('fills', 'update', [f]);
  }

  private emitMember(o: MemberOrder) {
    this.emit('orders', 'update', [publicOrder(o)]);
    this.emit('account', 'update', this.accountOf());
  }

  private accountOf(): Account {
    let equity = this.cash;
    let shortValue = 0;
    let marginUsed = 0;
    const rows = [...this.positions].map(([symbol, p]) => {
      const s = this.syms.get(symbol)!;
      const value = Math.floor((s.last * p.qty) / 10 ** s.qd);
      equity += value;
      if (p.qty < 0) shortValue -= value;
      marginUsed += p.locked;
      const avg = p.qty ? Math.round((p.cost * 10 ** s.qd) / p.qty) : 0;
      return { symbol, p, s, value, avg };
    });
    const maintenance = Math.ceil(shortValue * 0.3);
    const positions = rows.map(({ symbol, p, s, value, avg }) => ({
      symbol,
      qty: fromUnits(p.qty, s.qd),
      side: p.qty < 0 ? ('short' as const) : ('long' as const),
      avgPx: fromUnits(avg, PRICE_DECIMALS),
      last: fromUnits(s.last, PRICE_DECIMALS),
      unrealizedPnl: fromUnits(value - p.cost, PRICE_DECIMALS),
      realizedPnl: fromUnits(0, PRICE_DECIMALS),
      locked: fromUnits(p.locked, PRICE_DECIMALS),
      buyInPx:
        p.qty < 0
          ? fromUnits(s.last + Math.floor(((equity - maintenance) * 10 ** s.qd) / (1.3 * -p.qty)), PRICE_DECIMALS)
          : null,
    }));
    const marginStatus =
      shortValue === 0 ? 'none' : equity < maintenance ? 'buy_in' : equity * 2 < maintenance * 3 ? 'warning' : 'ok';
    const tier = tierForVolume(this.volume30d / 100);
    const next = FEE_TIERS[tier + 1];
    return {
      cash: fromUnits(this.cash, PRICE_DECIMALS),
      reserved: fromUnits(this.reservedCash(), PRICE_DECIMALS),
      equity: fromUnits(equity, PRICE_DECIMALS),
      marginUsed: fromUnits(marginUsed, PRICE_DECIMALS),
      available: fromUnits(this.freeCash(), PRICE_DECIMALS),
      shortValue: fromUnits(shortValue, PRICE_DECIMALS),
      maintenance: fromUnits(maintenance, PRICE_DECIMALS),
      marginStatus,
      realizedPnl: fromUnits(this.realized, PRICE_DECIMALS),
      borrowFees: fromUnits(0, PRICE_DECIMALS),
      borrowRatePct: '0.0200',
      lastBuyIn: null,
      positions,
      season: this.currentSeason,
      feeTier: tier,
      volume30d: fromUnits(this.volume30d, PRICE_DECIMALS),
      nextTierAt: next ? fromUnits(next.minVolume * 100, PRICE_DECIMALS) : null,
    };
  }
}

function publicOrder(o: MemberOrder): Order {
  const { remaining: _r, priceCents: _p, ...rest } = o;
  return { ...rest };
}

function best(m: Map<number, number>, side: 'bids' | 'asks'): number | null {
  let b: number | null = null;
  for (const px of m.keys()) if (b === null || (side === 'bids' ? px > b : px < b)) b = px;
  return b;
}

function diff(prev: Map<number, number>, next: Map<number, number>, qd: number): Level[] {
  const out: Level[] = [];
  for (const [px, q] of next) if (prev.get(px) !== q) out.push([fromUnits(px, PRICE_DECIMALS), fromUnits(q, qd)]);
  for (const px of prev.keys()) if (!next.has(px)) out.push([fromUnits(px, PRICE_DECIMALS), fromUnits(0, qd)]);
  return out;
}

function candle(t: number, o: number, h: number, l: number, c: number, v: number, qd: number): Candle {
  return {
    t,
    o: fromUnits(o, PRICE_DECIMALS),
    h: fromUnits(h, PRICE_DECIMALS),
    l: fromUnits(l, PRICE_DECIMALS),
    c: fromUnits(c, PRICE_DECIMALS),
    v: fromUnits(v, qd),
  };
}

/** Fold one print into the newest bar (or open a new one); returns the bar. */
function bump(series: Candle[], iv: CandleInterval, t: number, px: number, qty: number, qd: number): Candle {
  const ms = INTERVAL_MS[iv];
  const start = Math.floor(t / ms) * ms;
  const lastBar = series[series.length - 1];
  const p = fromUnits(px, PRICE_DECIMALS);
  if (!lastBar || lastBar.t < start) {
    const bar = { t: start, o: p, h: p, l: p, c: p, v: fromUnits(qty, qd) };
    series.push(bar);
    if (series.length > HISTORY * 2) series.splice(0, series.length - HISTORY);
    return { ...bar };
  }
  const cents = (s: string) => Math.round(Number(s) * 100);
  lastBar.h = fromUnits(Math.max(cents(lastBar.h), px), PRICE_DECIMALS);
  lastBar.l = fromUnits(Math.min(cents(lastBar.l), px), PRICE_DECIMALS);
  lastBar.c = p;
  lastBar.v = fromUnits(Math.round(Number(lastBar.v) * 10 ** qd) + qty, qd);
  return { ...lastBar };
}

function gauss(r: () => number): number {
  const u = Math.max(1e-12, r());
  return Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * r());
}

function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}
