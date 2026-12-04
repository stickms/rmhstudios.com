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
