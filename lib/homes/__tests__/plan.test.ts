import { describe, expect, it } from 'vitest';
import { layoutPlan, MIN_CORE, sidesFor } from '../plan';

const BOX = { x: 0, y: 0, w: 568, h: 468 };
const area = (b: { w: number; h: number }) => b.w * b.h;

describe('plan layout', () => {
  it('tiles the building: the core and the rooms add up to the box', () => {
    const l = layoutPlan([10, 20, 30, 15], 0.25, BOX);
    const sum = area(l.core) + l.rooms.reduce((a, r) => a + area(r), 0);
    expect(sum).toBeCloseTo(area(BOX), 0);
    expect(l.rooms).toHaveLength(4);
  });
  it('gives the core its share of the area, with a floor', () => {
    expect(area(layoutPlan([1, 1], 0.3, BOX).core) / area(BOX)).toBeCloseTo(0.3, 1);
    expect(area(layoutPlan([1, 1], 0, BOX).core) / area(BOX)).toBeCloseTo(MIN_CORE, 1);
  });
  it('splits the rooms across both sides of the core', () => {
    const sides = sidesFor([40, 30, 20, 10]);
    expect(sides).toContain('top');
    expect(sides).toContain('bottom');
  });
  it('puts one room on one side', () => {
    expect(sidesFor([5])).toEqual(['top']);
  });
});
