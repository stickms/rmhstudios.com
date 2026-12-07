import { describe, expect, it } from 'vitest';
import { ARC_FROM, ARC_HIGH, ARC_LOW, ARC_TO, arcColor, arcSegment, arcSlope, arcY } from '../ui/arc-math';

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
