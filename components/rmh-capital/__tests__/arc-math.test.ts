import { describe, expect, it } from 'vitest';
import {
  ARC_FROM,
  ARC_HIGH,
  ARC_LOW,
  ARC_TO,
  arcColor,
  arcCurveY,
  arcSegment,
  arcSegmentYs,
  arcSlope,
  arcY,
  evenStops,
  stationPlace,
} from '../ui/arc-math';

/** The four numbers after M and C in a segment path. */
function points(d: string): number[] {
  return (d.match(/-?\d+(\.\d+)?/g) ?? []).map(Number);
}

describe('the company arc', () => {
  it('rises from the lowest point at the first station to the highest at the end of the last segment', () => {
    expect(arcY(0, 6)).toBe(ARC_LOW);
    expect(arcY(6, 6)).toBeCloseTo(ARC_HIGH, 6);
    for (let i = 1; i <= 6; i += 1) expect(arcY(i, 6)).toBeLessThan(arcY(i - 1, 6));
    // It eases out: the first step climbs further than the last.
    expect(arcY(0, 6) - arcY(1, 6)).toBeGreaterThan(arcY(5, 6) - arcY(6, 6));
    // Out of range clamps to the ends.
    expect(arcY(-1, 6)).toBe(ARC_LOW);
    expect(arcY(9, 6)).toBeCloseTo(ARC_HIGH, 6);
  });

  it('stays inside the 0..100 viewBox', () => {
    for (let i = 0; i < 6; i += 1) {
      const [x0, y0, x1, y1, x2, y2, x3, y3] = points(arcSegment(i, 6));
      for (const v of [x0, y0, x1, y1, x2, y2, x3, y3]) {
        expect(v).toBeGreaterThanOrEqual(0);
        expect(v).toBeLessThanOrEqual(100);
      }
      expect(x0).toBe(0);
      expect(x3).toBe(100);
    }
  });

  it('joins each segment to the next at the same height and with the same slope', () => {
    for (let i = 0; i < 5; i += 1) {
      const a = points(arcSegment(i, 6));
      const b = points(arcSegment(i + 1, 6));
      // End of one is the start of the next.
      expect(a[7]).toBeCloseTo(b[1]!, 2);
      // The incoming handle and the outgoing handle are collinear through the joint: equal slopes.
      const inSlope = (a[7]! - a[5]!) / (100 - a[4]!);
      const outSlope = (b[3]! - b[1]!) / b[2]!;
      expect(inSlope).toBeCloseTo(outSlope, 2);
      expect(outSlope).toBeCloseTo(arcSlope(i + 1, 6) / 100, 2);
    }
  });

  it('mixes the ink from emerald at the first station to cobalt at the last', () => {
    expect(arcColor(0, 6)).toBe(ARC_FROM);
    expect(arcColor(6, 6)).toBe(ARC_TO);
    expect(arcColor(3, 6)).toBe('#135590');
    expect(arcColor(0, 0)).toBe(ARC_FROM);
    expect(arcColor(9, 6)).toBe(ARC_TO);
  });
});

describe('six stations, five segments', () => {
  it('rises from 86% to 14% of the band: the first station is the lowest, the sixth the highest', () => {
    expect(ARC_LOW).toBe(86);
    expect(ARC_HIGH).toBe(14);
    expect(arcY(0, 5)).toBe(86);
    expect(arcY(5, 5)).toBeCloseTo(14, 6);
    // Steep at the first check, flatter toward the final sale.
    const rise = [0, 1, 2, 3, 4].map((i) => arcY(i, 5) - arcY(i + 1, 5));
    for (let i = 1; i < rise.length; i += 1) expect(rise[i]!).toBeLessThan(rise[i - 1]!);
    // The curve is clearly a climb: the first stretch rises more than a fifth of the band.
    expect(rise[0]!).toBeGreaterThan(20);
  });

  it('puts the ball on each station at the right tape position, and the stations evenly between two rests', () => {
    const stops = evenStops(4000, 5600, 6);
    expect(stops).toEqual([4000, 4320, 4640, 4960, 5280, 5600]);
    stops.forEach((p, i) => expect(stationPlace(p, stops)).toBeCloseTo(i, 9));
    expect(arcCurveY(stationPlace(4000, stops), 5)).toBeCloseTo(arcSegmentYs(0, 5)[0], 6);
    expect(arcCurveY(stationPlace(5600, stops), 5)).toBeCloseTo(arcSegmentYs(4, 5)[3], 6);
    expect(evenStops(10, 20, 1)).toEqual([10]);
  });

  it('moves the ball no faster than the stations are apart: five stretches over the tape travel, never a jump', () => {
    const stops = evenStops(4000, 5600, 6);
    let last = 0;
    for (let pos = 3900; pos <= 5700; pos += 1) {
      const t = stationPlace(pos, stops);
      // One px of tape moves the place by at most 5 / 1600 of a stretch.
      expect(t - last).toBeLessThanOrEqual(5 / 1600 + 1e-9);
      last = t;
    }
  });
});

describe('the ball on the drawn line', () => {
  it('sits on every station and on the segment ends exactly', () => {
    for (let i = 0; i <= 6; i += 1) expect(arcCurveY(i, 6)).toBeCloseTo(i === 6 ? arcSegmentYs(5, 6)[3] : arcSegmentYs(i, 6)[0], 6);
    // Out of range holds the ends.
    expect(arcCurveY(-3, 6)).toBe(arcCurveY(0, 6));
    expect(arcCurveY(9, 6)).toBeCloseTo(arcCurveY(6, 6), 6);
  });

  it('follows the segment Bezier, not the sine: it never leaves the stroke', () => {
    // The path's x is linear in the Bezier parameter, so the curve at fraction f is the Bezier at f. Compare with a
    // dense sampling of the same cubic.
    const [y0, y1, y2, y3] = arcSegmentYs(2, 6);
    for (let k = 0; k <= 10; k += 1) {
      const f = k / 10;
      const g = 1 - f;
      expect(arcCurveY(2 + f, 6)).toBeCloseTo(g * g * g * y0 + 3 * g * g * f * y1 + 3 * g * f * f * y2 + f * f * f * y3, 6);
    }
    // And it is within a hair of the ideal sine the segments approximate.
    for (let k = 0; k <= 60; k += 1) expect(Math.abs(arcCurveY(k / 10, 6) - arcY(k / 10, 6))).toBeLessThan(0.3);
  });

  it('only ever climbs', () => {
    let last = Number.POSITIVE_INFINITY;
    for (let k = 0; k <= 600; k += 1) {
      const y = arcCurveY(k / 100, 6);
      expect(y).toBeLessThanOrEqual(last + 1e-9);
      last = y;
    }
  });
});

describe('where the tape puts the ball', () => {
  const stops = [2400, 3200, 4000, 4800, 5600, 6400];

  it('is exactly the station at each stop, whatever the spacing', () => {
    stops.forEach((p, i) => expect(stationPlace(p, stops)).toBe(i));
    const uneven = [100, 450, 1000, 1100];
    uneven.forEach((p, i) => expect(stationPlace(p, uneven)).toBe(i));
  });

  it('runs linearly between two stops, and never jumps', () => {
    expect(stationPlace(2800, stops)).toBeCloseTo(0.5, 9);
    expect(stationPlace(5800, stops)).toBeCloseTo(4.25, 9);
    let last = 0;
    for (let pos = 2000; pos <= 7000; pos += 1) {
      const t = stationPlace(pos, stops);
      expect(t - last).toBeLessThan(1 / 800 + 1e-9);
      expect(t).toBeGreaterThanOrEqual(last);
      last = t;
    }
  });

  it('waits at the first station before it and stays at the last after it', () => {
    expect(stationPlace(0, stops)).toBe(0);
    expect(stationPlace(2399, stops)).toBe(0);
    expect(stationPlace(6400, stops)).toBe(5);
    expect(stationPlace(99999, stops)).toBe(5);
  });

  it('is calm without stops', () => {
    expect(stationPlace(500, [])).toBe(0);
    expect(stationPlace(500, [100])).toBe(0);
    expect(stationPlace(500, [300, 300])).toBe(1);
  });
});
