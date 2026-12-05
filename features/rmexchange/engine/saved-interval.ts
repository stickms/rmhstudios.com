/** The chart interval the reader last picked on this device (registered in lib/device-data/registry.ts). */
import { CHART_INTERVALS, type ChartInterval } from './types';

const KEY = 'rmexchange.chartInterval';

/** The remembered interval, else 1m. */
export function savedInterval(): ChartInterval {
  try {
    const v = globalThis.localStorage?.getItem(KEY);
    return CHART_INTERVALS.includes(v as ChartInterval) ? (v as ChartInterval) : '1m';
  } catch {
    return '1m';
  }
}

export function saveInterval(interval: ChartInterval) {
  try {
    globalThis.localStorage?.setItem(KEY, interval);
  } catch {
    // Private mode or storage full: the pick just isn't remembered.
  }
}
