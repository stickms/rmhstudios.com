/**
 * What the chart remembers on this device: drawings per symbol and the indicator settings. Both keys are registered
 * in lib/device-data/registry.ts. Storage that is off or full only means nothing is remembered.
 */
import { parse, serialize, type Drawing } from './drawings';

const DRAWINGS_PREFIX = 'rmexchange.drawings.';
const INDICATORS_KEY = 'rmexchange.indicators';

export interface IndicatorPrefs {
  ma: { on: boolean; period: number };
  ema: { on: boolean; period: number };
  vwap: { on: boolean };
  bb: { on: boolean };
  volume: { on: boolean };
  rsi: { on: boolean };
  macd: { on: boolean };
}

export const DEFAULT_INDICATORS: IndicatorPrefs = {
  ma: { on: false, period: 20 },
  ema: { on: false, period: 20 },
  vwap: { on: false },
  bb: { on: false },
  volume: { on: true },
  rsi: { on: false },
  macd: { on: false },
};

export const PERIOD_MIN = 2;
export const PERIOD_MAX = 200;

export function clampPeriod(n: number): number {
  return Number.isFinite(n) ? Math.min(PERIOD_MAX, Math.max(PERIOD_MIN, Math.round(n))) : 20;
}

function read(key: string): string | null {
  try {
    return globalThis.localStorage?.getItem(key) ?? null;
  } catch {
    return null;
  }
}

function write(key: string, value: string | null) {
  try {
    if (value === null) globalThis.localStorage?.removeItem(key);
    else globalThis.localStorage?.setItem(key, value);
  } catch {
    // Private mode or storage full.
  }
}

export function loadDrawings(symbol: string): Drawing[] {
  return parse(read(DRAWINGS_PREFIX + symbol));
}

export function saveDrawings(symbol: string, drawings: readonly Drawing[]) {
  write(DRAWINGS_PREFIX + symbol, drawings.length ? serialize(drawings) : null);
}

/** The saved settings merged over the defaults, so a new indicator or a damaged value falls back cleanly. */
export function loadIndicators(): IndicatorPrefs {
  let saved: Partial<Record<keyof IndicatorPrefs, Record<string, unknown>>>;
  try {
    saved = JSON.parse(read(INDICATORS_KEY) ?? '{}') ?? {};
  } catch {
    saved = {};
  }
  const out = structuredClone(DEFAULT_INDICATORS);
  for (const k of Object.keys(out) as (keyof IndicatorPrefs)[]) {
    const s = saved[k];
    if (!s || typeof s !== 'object') continue;
    if (typeof s.on === 'boolean') out[k].on = s.on;
    if ('period' in out[k] && typeof s.period === 'number') (out[k] as { period: number }).period = clampPeriod(s.period);
  }
  return out;
}

export function saveIndicators(prefs: IndicatorPrefs) {
  write(INDICATORS_KEY, JSON.stringify(prefs));
}
