import { describe, expect, it } from 'vitest';
import { mulberry32 } from '@/lib/core/rng';
import {
  bandwidthFor,
  estimateReleaseTimes,
  hdrMask,
  inWindow,
  RELEASE_BW_MAX,
  RELEASE_BW_MIN,
  releaseZoneOf,
  stretches,
  wrappedKde,
  type ReleaseGroup,
} from './release-times';

const at = (h: number, m = 0) => h * 60 + m;
const day = (i: number) => `2026-09-${String(1 + i).padStart(2, '0')}`;

/** `count` reports on each of `days` days, spread evenly over `spread` minutes from `start`. */
function cluster(start: number, spread: number, days: number, count: number, dayOffset = 0): ReleaseGroup[] {
  const out: ReleaseGroup[] = [];
  for (let d = 0; d < days; d++) {
    for (let k = 0; k < count; k++) {
      out.push({
        day: day(d + dayOffset),
        minute: (start + Math.round((spread * k) / Math.max(1, count - 1))) % 1440,
        n: 1,
      });
    }
  }
  return out;
}

/** Self-reported noise: `count` reports at random minutes on random days. */
function noise(count: number, seed: number): ReleaseGroup[] {
  const rnd = mulberry32(seed);
  return Array.from({ length: count }, () => ({
    day: day(Math.floor(rnd() * 28)),
    minute: Math.floor(rnd() * 1440),
    n: 1,
  }));
}

describe('estimateReleaseTimes', () => {
  it('finds one tight window under noise and reports its share and days', () => {
    const est = estimateReleaseTimes([...cluster(at(14, 0), 20, 8, 5), ...noise(15, 1)]);
    expect(est.verdict).toBe('windows');
    expect(est.windows).toHaveLength(1);
    const w = est.windows[0]!;
    expect(w.start).toBeGreaterThanOrEqual(at(13, 50));
    expect(w.end).toBeLessThanOrEqual(at(14, 40));
    expect(inWindow(w.peak, w.start, w.end)).toBe(true);
    expect(w.days).toBeGreaterThanOrEqual(8);
    expect(w.reports).toBeGreaterThanOrEqual(32);
    expect(w.share).toBeGreaterThan(0.5);
  });

  it('keeps a range when the school spreads a release over an hour', () => {
    const est = estimateReleaseTimes(cluster(at(9, 0), 60, 6, 7));
    const w = est.windows[0]!;
    expect(est.verdict).toBe('windows');
    expect(w.end - w.start).toBeGreaterThanOrEqual(40);
    expect(w.start).toBeGreaterThanOrEqual(at(8, 50));
    expect(w.end).toBeLessThanOrEqual(at(10, 10));
  });

  it('shows two habits as two windows, the larger first', () => {
    const est = estimateReleaseTimes([...cluster(at(10, 0), 10, 6, 4), ...cluster(at(16, 30), 10, 4, 4, 10)]);
    expect(est.windows).toHaveLength(2);
    expect(est.windows[0]!.reports).toBeGreaterThan(est.windows[1]!.reports);
    expect(inWindow(at(10, 5), est.windows[0]!.start, est.windows[0]!.end)).toBe(true);
    expect(inWindow(at(16, 35), est.windows[1]!.start, est.windows[1]!.end)).toBe(true);
  });

  it('keeps a cluster that straddles midnight as one window', () => {
    const est = estimateReleaseTimes(cluster(at(23, 50), 20, 6, 4));
    expect(est.windows).toHaveLength(1);
    const w = est.windows[0]!;
    expect(w.start).toBeGreaterThan(w.end);
    expect(inWindow(0, w.start, w.end)).toBe(true);
  });

  it('says spread when reports cover the day', () => {
    expect(estimateReleaseTimes(noise(200, 7)).verdict).toBe('spread');
  });

  it('says thin under ten reports or on one day', () => {
    expect(estimateReleaseTimes(cluster(at(12, 0), 5, 3, 3)).verdict).toBe('thin');
    const oneDay = estimateReleaseTimes(cluster(at(12, 0), 5, 1, 30));
    expect(oneDay.verdict).toBe('thin');
    expect(oneDay.windows).toEqual([]);
  });

  it('does not call one huge wave day a habit', () => {
    // 40 reports at 9 AM on one day and a daily 3 PM habit: the habit wins on days, and 9 AM is never a window.
    const est = estimateReleaseTimes([...cluster(at(9, 0), 10, 1, 40), ...cluster(at(15, 0), 10, 10, 3, 1)]);
    expect(est.windows.some((w) => inWindow(at(15, 5), w.start, w.end))).toBe(true);
    expect(est.windows.some((w) => inWindow(at(9, 5), w.start, w.end))).toBe(false);
  });

  it('ignores malformed groups', () => {
    const est = estimateReleaseTimes([
      { day: day(0), minute: -1, n: 5 },
      { day: day(0), minute: 1440, n: 5 },
      { day: day(0), minute: 3.5, n: 5 },
      { day: '', minute: 10, n: 5 },
      { day: day(0), minute: 10, n: 0 },
    ]);
    expect(est.reports).toBe(0);
    expect(est.verdict).toBe('thin');
  });
});

describe('the pieces', () => {
  it('bounds the bandwidth', () => {
    expect(bandwidthFor(1)).toBe(RELEASE_BW_MAX);
    expect(bandwidthFor(1e9)).toBe(RELEASE_BW_MIN);
    expect(bandwidthFor(0)).toBe(RELEASE_BW_MAX);
  });

  it('normalises the density and wraps it round midnight', () => {
    const hist = Array.from({ length: 1440 }, () => 0);
    hist[0] = 1;
    const d = wrappedKde(hist, 10);
    expect(d.reduce((a, b) => a + b, 0)).toBeCloseTo(1, 9);
    expect(d[1439]).toBeCloseTo(d[1]!, 12);
  });

  it('takes the highest-density minutes up to the mass', () => {
    const d = Array.from({ length: 1440 }, (_, i) => (i < 10 ? 0.06 : 0.4 / 1430));
    expect(hdrMask(d, 0.5).filter(Boolean)).toHaveLength(9);
  });

  it('closes short gaps and keeps a stretch across midnight whole', () => {
    const mask = Array.from({ length: 1440 }, (_, i) => i >= 1430 || i <= 5 || (i >= 15 && i <= 30) || i === 600);
    expect(stretches(mask, 20)).toEqual([
      [600, 600],
      [1430, 30],
    ]);
  });
});

describe('releaseZoneOf', () => {
  it('names each state its main zone, Eastern by default', () => {
    expect(releaseZoneOf('AZ')).toBe('America/Phoenix');
    expect(releaseZoneOf('CA')).toBe('America/Los_Angeles');
    expect(releaseZoneOf('TX', 'Lubbock')).toBe('America/Chicago');
    expect(releaseZoneOf('TX', 'El Paso')).toBe('America/Denver');
    expect(releaseZoneOf('NY')).toBe('America/New_York');
    expect(releaseZoneOf(null)).toBe('America/New_York');
  });
});
