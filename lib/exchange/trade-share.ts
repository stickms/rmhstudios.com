/**
 * Trade-share cards (RMexcHange R10): the pure half. FIFO round-trip matching over a member's own fills, the P&L of
 * a round trip or an open position, the chart bucket for a holding period, and the mini chart's geometry.
 *
 * Client-safe and side-effect free, so the server snapshot (`trade-share.server.ts`), the feed card and the tests share
 * one definition. Money is integer cents and quantity integer units of 10^-qtyDecimals, as BigInt throughout: a P&L
 * is never a float until it is drawn.
 */

export interface ShareFill {
  id: string;
  orderId: string;
  side: 'buy' | 'sell';
  /** Price in cents. */
  px: bigint;
  /** Quantity in units of 10^-qtyDecimals. */
  qty: bigint;
  /** Fee in cents. */
  fee: bigint;
  ts: number;
}

/** What a closed round trip or an open position comes to. */
export interface TradeResult {
  qty: bigint;
  /** Average entry price in cents (before fees). */
  entryPx: bigint;
  /** Average exit price in cents, or the current mid for an open position. */
  exitPx: bigint;
  entryAt: number;
  exitAt: number;
  /** P&L in cents, net of every fee paid on the matched quantity. */
  pnl: bigint;
  /** P&L over cost basis (entry notional + buy fees), in basis points. */
  pnlBp: number;
}

interface Lot {
  qty: bigint;
  px: bigint;
  /** Buy fee still attached to the lot's remaining quantity, in cents. */
  fee: bigint;
  ts: number;
}

interface Trip {
  qty: bigint;
  /** Σ entry px × qty, in cent-units (cents × 10^qtyDecimals). */
  entryCU: bigint;
  exitCU: bigint;
  /** Buy fees prorated to the matched quantity; part of the cost basis. */
  buyFees: bigint;
  sellFees: bigint;
  entryAt: number;
  exitAt: number;
  /** A sell found no lot to match (history older than what was read): the trip cannot be priced. */
  incomplete: boolean;
}

/** a / b rounded half away from zero. */
export function divRound(a: bigint, b: bigint): bigint {
  const neg = a < 0n !== b < 0n;
  const [x, y] = [a < 0n ? -a : a, b < 0n ? -b : b];
  const q = (x * 2n + y) / (y * 2n);
  return neg ? -q : q;
}

function result(
  qty: bigint,
  entryCU: bigint,
  exitCU: bigint,
  buyFees: bigint,
  sellFees: bigint,
  scale: bigint,
  entryAt: number,
  exitAt: number,
) {
  const cost = divRound(entryCU, scale) + buyFees;
  const pnl = divRound(exitCU - entryCU, scale) - buyFees - sellFees;
  return {
    qty,
    entryPx: divRound(entryCU, qty),
    exitPx: divRound(exitCU, qty),
    entryAt,
    exitAt,
    pnl,
    pnlBp: cost > 0n ? Number(divRound(pnl * 10_000n, cost)) : 0,
  } satisfies TradeResult;
}

/**
 * Match a member's fills in one symbol, oldest first, FIFO: each sell order closes the oldest open buy lots. Returns
 * the round trips keyed by sell order id (several partial fills of one sell order are one round trip) and the lots
 * still open. Buy fees are prorated to the quantity a sell takes from each lot; the sell's own fees are all its.
 */
export function matchFifo(fills: readonly ShareFill[], qtyDecimals: number) {
  const scale = 10n ** BigInt(qtyDecimals);
  const ordered = [...fills].sort((a, b) => a.ts - b.ts || (BigInt(a.id) < BigInt(b.id) ? -1 : 1));
  const lots: Lot[] = [];
  const trips = new Map<string, Trip>();
  for (const f of ordered) {
    if (f.side === 'buy') {
      lots.push({ qty: f.qty, px: f.px, fee: f.fee, ts: f.ts });
      continue;
    }
    let trip = trips.get(f.orderId);
    if (!trip) {
      trip = {
        qty: 0n,
        entryCU: 0n,
        exitCU: 0n,
        buyFees: 0n,
        sellFees: 0n,
        entryAt: f.ts,
        exitAt: f.ts,
        incomplete: false,
      };
      trips.set(f.orderId, trip);
    }
    trip.qty += f.qty;
    trip.exitCU += f.px * f.qty;
    trip.sellFees += f.fee;
    trip.exitAt = Math.max(trip.exitAt, f.ts);
    let left = f.qty;
    while (left > 0n && lots.length) {
      const lot = lots[0]!;
      const take = left < lot.qty ? left : lot.qty;
      const fee = take === lot.qty ? lot.fee : (lot.fee * take) / lot.qty;
      trip.entryCU += lot.px * take;
      trip.buyFees += fee;
      trip.entryAt = Math.min(trip.entryAt, lot.ts);
      lot.qty -= take;
      lot.fee -= fee;
      left -= take;
      if (lot.qty === 0n) lots.shift();
    }
    if (left > 0n) trip.incomplete = true;
  }
  const closed = new Map<string, TradeResult>();
  for (const [orderId, t] of trips)
    if (!t.incomplete && t.qty > 0n)
      closed.set(orderId, result(t.qty, t.entryCU, t.exitCU, t.buyFees, t.sellFees, scale, t.entryAt, t.exitAt));
  return { closed, open: lots, scale };
}

/** The open position left by FIFO, valued at `mark` (cents) at time `now`. Null when flat. */
export function openResult(lots: readonly Lot[], mark: bigint, scale: bigint, now: number): TradeResult | null {
  const qty = lots.reduce((s, l) => s + l.qty, 0n);
  if (qty <= 0n) return null;
  const entryCU = lots.reduce((s, l) => s + l.px * l.qty, 0n);
  const fees = lots.reduce((s, l) => s + l.fee, 0n);
  return result(qty, entryCU, mark * qty, fees, 0n, scale, Math.min(...lots.map((l) => l.ts)), now);
}

/** The sign rule: zero is a gain (green), anything below is a loss (red). */
export function pnlTone(pnlBp: number): 'gain' | 'loss' {
  return pnlBp >= 0 ? 'gain' : 'loss';
}

export type ShareInterval = '1m' | '5m' | '1h';
const INTERVAL_MS: Record<ShareInterval, number> = { '1m': 60_000, '5m': 300_000, '1h': 3_600_000 };

/** The candle bucket for a holding period: 1m up to 3 hours, 5m up to 2 days, 1h beyond. */
export function chartInterval(holdMs: number): ShareInterval {
  if (holdMs <= 3 * 3_600_000) return '1m';
  if (holdMs <= 2 * 86_400_000) return '5m';
  return '1h';
}

/** The time window a chart covers: the hold, padded each side by a tenth of it (at least two buckets). */
export function chartWindow(entryAt: number, exitAt: number): { interval: ShareInterval; from: number; to: number } {
  const interval = chartInterval(exitAt - entryAt);
  const pad = Math.max(2 * INTERVAL_MS[interval], Math.round((exitAt - entryAt) / 10));
  return { interval, from: entryAt - pad, to: exitAt + pad };
}

/** At most this many points are frozen into a card. */
export const MAX_CHART_POINTS = 120;

/** Thin a [t, close] series to at most `max` points, keeping the first and last. */
export function thinPoints(points: readonly (readonly [number, number])[], max = MAX_CHART_POINTS): [number, number][] {
  if (points.length <= max) return points.map(([t, c]) => [t, c]);
  const out: [number, number][] = [];
  const step = (points.length - 1) / (max - 1);
  for (let i = 0; i < max; i++) {
    const [t, c] = points[Math.round(i * step)]!;
    out.push([t, c]);
  }
  return out;
}

export interface SparkGeometry {
  /** The SVG path of the closes. Empty when there is nothing to draw. */
  d: string;
  entry: { x: number; y: number };
  exit: { x: number; y: number };
}

/**
 * Geometry of the mini chart in a `w`×`h` box: the close line, and the entry and exit markers at their own price and
 * time. The price range includes both markers, so they are never off the chart.
 */
export function sparkGeometry(
  points: readonly (readonly [number, number])[],
  entry: { t: number; px: number },
  exit: { t: number; px: number },
  w: number,
  h: number,
  pad = 6,
): SparkGeometry {
  const ts = [...points.map((p) => p[0]), entry.t, exit.t];
  const ps = [...points.map((p) => p[1]), entry.px, exit.px];
  const [t0, t1] = [Math.min(...ts), Math.max(...ts)];
  const [p0, p1] = [Math.min(...ps), Math.max(...ps)];
  const x = (t: number) => pad + ((t - t0) / (t1 - t0 || 1)) * (w - 2 * pad);
  const y = (p: number) => h - pad - ((p - p0) / (p1 - p0 || 1)) * (h - 2 * pad);
  const r = (n: number) => Math.round(n * 10) / 10;
  const d = points.map(([t, c], i) => `${i ? 'L' : 'M'}${r(x(t))} ${r(y(c))}`).join(' ');
  return {
    d,
    entry: { x: r(x(entry.t)), y: r(y(entry.px)) },
    exit: { x: r(x(exit.t)), y: r(y(exit.px)) },
  };
}

/** Holding time in words-free units: "45m", "3h 20m", "2d 4h". */
export function holdLabel(ms: number): string {
  const m = Math.max(0, Math.floor(ms / 60_000));
  if (m < 60) return `${m}m`;
  const h = Math.floor(m / 60);
  if (h < 48) return m % 60 ? `${h}h ${m % 60}m` : `${h}h`;
  const d = Math.floor(h / 24);
  return h % 24 ? `${d}d ${h % 24}h` : `${d}d`;
}

/** Cents as a decimal string ("12345" -> "123.45", "-5" -> "-0.05"). */
export function centsToDec(cents: bigint): string {
  const neg = cents < 0n;
  const s = (neg ? -cents : cents).toString().padStart(3, '0');
  return `${neg ? '-' : ''}${s.slice(0, -2)}.${s.slice(-2)}`;
}

/** Basis points as a signed percent string with two places ("1234" -> "+12.34", "0" -> "+0.00"). */
export function bpToPct(bp: number): string {
  const s = centsToDec(BigInt(bp));
  return bp >= 0 ? `+${s}` : s;
}

/** Units of 10^-decimals as a decimal string. */
export function unitsToDec(units: bigint, decimals: number): string {
  if (!decimals) return units.toString();
  const s = units.toString().padStart(decimals + 1, '0');
  return `${s.slice(0, -decimals)}.${s.slice(-decimals)}`;
}

/** Parse an exchange decimal string into integer units (truncating past `decimals`). */
export function decToUnits(s: string, decimals: number): bigint {
  const m = /^(-)?(\d+)(?:\.(\d+))?$/.exec(s.trim());
  if (!m) throw new Error(`not a decimal: ${s}`);
  const v = BigInt(m[2]! + (m[3] ?? '').slice(0, decimals).padEnd(decimals, '0'));
  return m[1] ? -v : v;
}

/** The card as every surface reads it: the frozen snapshot, serialized, plus who shared it. */
export interface TradeCard {
  id: string;
  postId: string;
  symbol: string;
  name: string;
  side: 'long';
  status: 'closed' | 'open';
  /** Null with the amount hidden: quantity times the price move is the amount. */
  qty: string | null;
  /** Prices as decimal strings in RMHUSD. */
  entryPx: string;
  exitPx: string;
  entryAt: number;
  exitAt: number;
  pnlBp: number;
  /** RMHUSD P&L as a decimal string; null when the member chose to show the percentage only. */
  pnl: string | null;
  season: string;
  chart: { interval: ShareInterval; points: [number, number][] };
  author: { name: string | null; handle: string | null; image: string | null };
  createdAt: string;
}
