import { describe, expect, it } from 'vitest';
import {
  fittingLabels,
  formatTick,
  formatValue,
  lastPointInView,
  minorTicks,
  nearestPoint,
  nudgeApart,
  placedPoints,
  plotScale,
  runPath,
  runTimings,
  seriesRuns,
  stepPoint,
  ticksInView,
} from '@/lib/rmhcalculator/plot-geometry';
import type { GraphPoint, GraphView } from '@/lib/rmhcalculator/types';

const MINUS = '−';

/** A small deterministic generator, so a failing case can be replayed from its seed. */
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

/** A series the model might return: finite points, with nulls and the odd non-finite value scattered through it. */
function randomSeries(seed: number): GraphPoint[] {
  const r = rng(seed);
  const n = 1 + Math.floor(r() * 120);
  return Array.from({ length: n }, (_, i) => {
    const x = -10 + (20 * i) / Math.max(1, n - 1);
    const roll = r();
    if (roll < 0.15) return [x, null];
    if (roll < 0.17) return [x, Number.NaN];
    if (roll < 0.19) return [x, roll < 0.18 ? Number.POSITIVE_INFINITY : Number.NEGATIVE_INFINITY];
    return [x, (r() - 0.5) * 40];
  });
}

const finite = (y: number | null): y is number => y !== null && Number.isFinite(y);

describe('seriesRuns: the pen lifts at every null', () => {
  // A fixed list of 200 seeds (deterministic), with its own time budget: the case makes thousands of assertions and
  // once ran past the default timeout on a loaded machine.
  it('never bridges a null or a non-finite y, over many random series', { timeout: 20_000 }, () => {
    for (let seed = 1; seed <= 200; seed++) {
      const points = randomSeries(seed);
      const runs = seriesRuns(points);
      for (const run of runs) {
        expect(run.length).toBeGreaterThan(0);
        for (let k = 0; k < run.length; k++) {
          // Every point of a run is finite, and the run's points are consecutive in the series: no index is skipped,
          // so no null lies between two points the pen joins.
          expect(finite(points[run[k].i][1])).toBe(true);
          if (k > 0) expect(run[k].i).toBe(run[k - 1].i + 1);
        }
        // The runs are maximal: the points just outside a run are breaks (or the series' ends).
        const before = run[0].i - 1;
        const after = run[run.length - 1].i + 1;
        if (before >= 0) expect(finite(points[before][1])).toBe(false);
        if (after < points.length) expect(finite(points[after][1])).toBe(false);
      }
      // Every finite point is drawn, exactly once.
      const drawn = runs.flatMap((run) => run.map((p) => p.i));
      const expected = points.flatMap(([, y], i) => (finite(y) ? [i] : []));
      expect(drawn).toEqual(expected);
    }
  });

  it('draws each run as one path that moves once and then only draws lines', () => {
    const points: GraphPoint[] = [
      [-2, 4],
      [-1, 1],
      [0, null],
      [1, 1],
      [2, 4],
      [3, null],
      [4, null],
      [5, 25],
    ];
    const runs = seriesRuns(points);
    expect(runs.map((r) => r.map((p) => p.i))).toEqual([[0, 1], [3, 4], [7]]);
    const scale = plotScale(
      { xMin: -2, xMax: 5, yMin: 0, yMax: 25 },
      { width: 700, height: 250, left: 0, right: 0, top: 0, bottom: 0 },
    );
    for (const run of runs) {
      const d = runPath(run, scale);
      expect(d.match(/M/g)?.length).toBe(1);
      expect(d.startsWith('M')).toBe(true);
      expect(d.match(/L/g)?.length ?? 0).toBe(run.length - 1);
    }
  });

  it('a 1/x asymptote is two runs, one each side of the null at 0', () => {
    const points: GraphPoint[] = Array.from({ length: 21 }, (_, i) => {
      const x = -1 + i / 10;
      return [x, Math.abs(x) < 1e-9 ? null : 1 / x];
    });
    const runs = seriesRuns(points);
    expect(runs).toHaveLength(2);
    expect(Math.max(...runs[0].map((p) => p.x))).toBeLessThan(0);
    expect(Math.min(...runs[1].map((p) => p.x))).toBeGreaterThan(0);
  });
});

describe('plotScale', () => {
  it('maps the window onto the plot rectangle, y upwards', () => {
    const s = plotScale(
      { xMin: -6, xMax: 6, yMin: -2, yMax: 40 },
      { width: 640, height: 480, left: 40, right: 20, top: 10, bottom: 30 },
    );
    expect(s.sx(-6)).toBe(40);
    expect(s.sx(6)).toBe(620);
    expect(s.sy(40)).toBe(10);
    expect(s.sy(-2)).toBe(450);
  });
});

describe('ticks and rules', () => {
  it('keeps the ticks in view, sorted and once each', () => {
    expect(ticksInView([4, -2, 0, 2, 2, 12, Number.NaN], -6, 6)).toEqual([-2, 0, 2, 4]);
  });

  it('rules five parts between ticks and carries the pitch to the edges', () => {
    const minor = minorTicks([-4, -2, 0, 2, 4], -5, 5);
    // Four between each pair of the five ticks, and the same 0.4 pitch past each end to the window's edge.
    expect(minor).toHaveLength(4 * 4 + 2 + 2);
    expect(minor[0]).toBeCloseTo(-4.8);
    expect(minor[minor.length - 1]).toBeCloseTo(4.8);
    for (const v of minor) {
      expect(v).toBeGreaterThanOrEqual(-5);
      expect(v).toBeLessThanOrEqual(5);
      // A minor rule never repeats a major one.
      expect([-4, -2, 0, 2, 4].some((t) => Math.abs(t - v) < 1e-9)).toBe(false);
    }
    for (let k = 1; k < minor.length; k++) expect(minor[k]).toBeGreaterThan(minor[k - 1]);
  });

  it('rules nothing without two ticks, and stops at its cap for an absurd window', () => {
    expect(minorTicks([0], -5, 5)).toEqual([]);
    expect(minorTicks([], -5, 5)).toEqual([]);
    expect(minorTicks([0, 1e-6], -1e6, 1e6).length).toBeLessThanOrEqual(400);
  });

  it('keeps only the labels that fit, from the start', () => {
    // Centres 0, 10, 20, 40 with 12px labels and a 6px gap: 10 collides with 0, 20 fits after 0, 40 fits.
    expect(fittingLabels([0, 10, 20, 40], [12, 12, 12, 12])).toEqual([0, 2, 3]);
  });
});

describe('nudgeApart: index tags never overlap', () => {
  it('leaves tags apart already where they are', () => {
    expect(nudgeApart([10, 50, 90], 14, 0, 100)).toEqual([10, 50, 90]);
  });

  it('pushes touching tags at least the minimum apart, in order, inside the range', () => {
    for (let seed = 1; seed <= 300; seed++) {
      const r = rng(seed);
      const n = 1 + Math.floor(r() * 4);
      const wanted = Array.from({ length: n }, () => r() * 300);
      const out = nudgeApart(wanted, 14, 7, 293);
      const order = wanted.map((_, i) => i).sort((a, b) => wanted[a] - wanted[b]);
      for (let k = 0; k < order.length; k++) {
        expect(out[order[k]]).toBeGreaterThanOrEqual(7 - 1e-9);
        expect(out[order[k]]).toBeLessThanOrEqual(293 + 1e-9);
        if (k > 0) expect(out[order[k]] - out[order[k - 1]]).toBeGreaterThanOrEqual(14 - 1e-9);
      }
    }
  });
});

describe('runTimings: how the pen draws', () => {
  const view = { xMin: -10, xMax: 10 };
  const run = (xs: number[]) => xs.map((x, i) => ({ i, x, y: 0 }));

  it('draws a single run over the full draw on the eased curve', () => {
    expect(runTimings([run([-10, 0, 10])], view, { draw: 2400, drawRuns: 1600 })).toEqual({
      eased: true,
      runs: [{ delay: 0, dur: 2400 }],
    });
  });

  it('draws runs with breaks across x on a linear clock', () => {
    const t = runTimings([run([-10, -1]), run([1, 10])], view, { draw: 2400, drawRuns: 1600 });
    expect(t.eased).toBe(false);
    // Run one starts at the window's start and lasts its 9/20 share; run two starts at x = 1, 11/20 of the way.
    expect(t.runs[0]).toEqual({ delay: 0, dur: 720 });
    expect(t.runs[1]).toEqual({ delay: 880, dur: 720 });
    // The pen is up between them: the second run starts after the first ends.
    expect(t.runs[1].delay).toBeGreaterThan(t.runs[0].delay + t.runs[0].dur);
  });

  it('gives a one-point run a moment, and clamps runs outside the window', () => {
    const t = runTimings([run([-12, -11]), run([0]), run([11, 12])], view, { draw: 2400, drawRuns: 1600 });
    for (const r of t.runs) {
      expect(r.delay).toBeGreaterThanOrEqual(0);
      expect(r.delay).toBeLessThanOrEqual(1600);
      expect(r.dur).toBeGreaterThanOrEqual(1);
    }
  });
});

describe('reading the points', () => {
  const view: GraphView = { xMin: 0, xMax: 10, yMin: 0, yMax: 10 };
  const scale = plotScale(view, { width: 100, height: 100, left: 0, right: 0, top: 0, bottom: 0 });
  const series = [
    {
      points: [
        [0, 1],
        [1, 2],
        [2, null],
        [3, 4],
        [4, 50],
        [5, 6],
      ] as GraphPoint[],
    },
    {
      points: [
        [0, 9],
        [2, 8],
        [4, 7],
      ] as GraphPoint[],
    },
  ];
  const placed = placedPoints(series, view, scale);

  it('places only finite points inside the window', () => {
    expect(placed[0].map((p) => p.x)).toEqual([0, 1, 3, 5]);
    expect(placed[1].map((p) => p.x)).toEqual([0, 2, 4]);
  });

  it('finds the nearest x first, then the nearest y among the series there', () => {
    // At x = 0 both series have a point: the pointer near y = 9 (py 10) reads series 2.
    expect(nearestPoint(placed, 1, 10)).toEqual([1, 0]);
    expect(nearestPoint(placed, 1, 90)).toEqual([0, 0]);
    // Nearest x wins over nearest distance: x = 1 is only in series 1.
    expect(nearestPoint(placed, 10, 10)).toEqual([0, 1]);
    expect(nearestPoint([[], []], 10, 10)).toBeNull();
  });

  it('steps by key, never off either end', () => {
    expect(stepPoint(placed, [0, 0], 'ArrowRight')).toEqual([0, 1]);
    expect(stepPoint(placed, [0, 0], 'ArrowLeft')).toEqual([0, 0]);
    expect(stepPoint(placed, [0, 3], 'ArrowRight')).toEqual([0, 3]);
    expect(stepPoint(placed, [0, 1], 'Home')).toEqual([0, 0]);
    expect(stepPoint(placed, [0, 1], 'End')).toEqual([0, 3]);
    expect(stepPoint(placed, [0, 0], 'PageDown')).toEqual([0, 1]);
    expect(stepPoint(placed, [0, 3], 'PageUp')).toEqual([0, 2]);
    // Down goes to the next series at its point nearest the same x (x = 3: series 2 has 2 and 4, 2 comes first).
    expect(stepPoint(placed, [0, 2], 'ArrowDown')).toEqual([1, 1]);
    expect(stepPoint(placed, [1, 2], 'ArrowUp')).toEqual([0, 2]);
    expect(stepPoint(placed, [1, 0], 'ArrowDown')).toEqual([1, 0]);
    expect(stepPoint(placed, [0, 0], 'a')).toBeNull();
  });

  it('pages a tenth of a long series', () => {
    const long = placedPoints(
      [{ points: Array.from({ length: 100 }, (_, i) => [i / 10, 1] as GraphPoint) }],
      view,
      scale,
    );
    expect(stepPoint(long, [0, 0], 'PageDown')).toEqual([0, 10]);
    expect(stepPoint(long, [0, 95], 'PageDown')).toEqual([0, 99]);
  });

  it("puts a series' tag at its last point in view", () => {
    expect(lastPointInView(series[0].points, view)).toEqual({ i: 5, x: 5, y: 6 });
    expect(lastPointInView([[0, null]], view)).toBeNull();
  });
});

describe('numbers on the plot', () => {
  it('writes negatives with the true minus sign', () => {
    expect(formatTick(-6)).toBe(`${MINUS}6`);
    expect(formatTick(-0.5)).toBe(`${MINUS}0.5`);
    expect(formatTick(0)).toBe('0');
    expect(formatTick(-0)).toBe('0');
    expect(formatTick(40)).toBe('40');
    expect(formatTick(2.5e-5)).toBe(`2.5e${MINUS}5`);
    expect(formatTick(-1e5)).toBe(`${MINUS}1.0e5`);
    expect(formatTick(-6)).not.toContain('-');
  });

  it('reads values to six significant figures', () => {
    expect(formatValue(1.5625)).toBe('1.5625');
    expect(formatValue(-Math.PI)).toBe(`${MINUS}3.14159`);
    expect(formatValue(1234567)).toBe('1.235e6');
  });
});
