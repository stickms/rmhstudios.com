/** Chart overlays from candle closes. Display only, so floats are fine here. */
import type { Candle } from './types';

export interface Point {
  t: number;
  value: number;
}

export function sma(candles: Candle[], period: number): Point[] {
  const out: Point[] = [];
  let sum = 0;
  for (let i = 0; i < candles.length; i++) {
    sum += Number(candles[i].c);
    if (i >= period) sum -= Number(candles[i - period].c);
    if (i >= period - 1) out.push({ t: candles[i].t, value: sum / period });
  }
  return out;
}

export function ema(candles: Candle[], period: number): Point[] {
  const k = 2 / (period + 1);
  const out: Point[] = [];
  let prev: number | null = null;
  for (const c of candles) {
    const v = Number(c.c);
    prev = prev === null ? v : v * k + prev * (1 - k);
    out.push({ t: c.t, value: prev });
  }
  return out.slice(period - 1);
}

/** Volume-weighted average of the typical price over the loaded bars. */
export function vwap(candles: Candle[]): Point[] {
  const out: Point[] = [];
  let pv = 0;
  let vol = 0;
  for (const c of candles) {
    const v = Number(c.v);
    const typical = (Number(c.h) + Number(c.l) + Number(c.c)) / 3;
    pv += typical * v;
    vol += v;
    if (vol > 0) out.push({ t: c.t, value: pv / vol });
  }
  return out;
}

export interface Band {
  t: number;
  upper: number;
  middle: number;
  lower: number;
}

/** Bollinger Bands: the `period` SMA of closes ± `mult` population standard deviations. */
export function bollinger(candles: Candle[], period = 20, mult = 2): Band[] {
  const out: Band[] = [];
  for (let i = period - 1; i < candles.length; i++) {
    let sum = 0;
    for (let j = i - period + 1; j <= i; j++) sum += Number(candles[j].c);
    const mean = sum / period;
    let sq = 0;
    for (let j = i - period + 1; j <= i; j++) sq += (Number(candles[j].c) - mean) ** 2;
    const sd = Math.sqrt(sq / period);
    out.push({ t: candles[i].t, upper: mean + mult * sd, middle: mean, lower: mean - mult * sd });
  }
  return out;
}

/** Wilder's RSI: the first average gain/loss is a plain mean of `period` changes, later ones are smoothed. */
export function rsi(candles: Candle[], period = 14): Point[] {
  const out: Point[] = [];
  let gain = 0;
  let loss = 0;
  for (let i = 1; i < candles.length; i++) {
    const d = Number(candles[i].c) - Number(candles[i - 1].c);
    const g = Math.max(d, 0);
    const l = Math.max(-d, 0);
    if (i <= period) {
      gain += g / period;
      loss += l / period;
      if (i < period) continue;
    } else {
      gain = (gain * (period - 1) + g) / period;
      loss = (loss * (period - 1) + l) / period;
    }
    out.push({ t: candles[i].t, value: loss === 0 ? 100 : 100 - 100 / (1 + gain / loss) });
  }
  return out;
}

export interface MacdPoint {
  t: number;
  macd: number;
  signal: number;
  hist: number;
}

/** EMA of plain values seeded with their first value (the convention `ema` above uses). */
function emaValues(values: number[], period: number): number[] {
  const k = 2 / (period + 1);
  const out: number[] = [];
  for (let i = 0; i < values.length; i++) out.push(i === 0 ? values[0] : values[i] * k + out[i - 1] * (1 - k));
  return out;
}

/** MACD: EMA(fast) - EMA(slow) of closes, its EMA(signal), and the difference; from the slow EMA's first full bar. */
export function macd(candles: Candle[], fast = 12, slow = 26, signal = 9): MacdPoint[] {
  const closes = candles.map((c) => Number(c.c));
  const f = emaValues(closes, fast);
  const s = emaValues(closes, slow);
  const line = closes.map((_, i) => f[i] - s[i]).slice(slow - 1);
  const sig = emaValues(line, signal);
  return line.map((m, i) => ({ t: candles[i + slow - 1].t, macd: m, signal: sig[i], hist: m - sig[i] }));
}
