import { describe, expect, it } from 'vitest';
import { crossingX, sharePoints, typicalCrossing } from './wrap-up';

const run = [
  { x: 0, y: 0 },
  { x: 10, y: 20 },
  { x: 40, y: 60 },
  { x: 90, y: 100 },
];

describe('sharePoints', () => {
  it('scales a running total to the share of its own total', () => {
    expect(sharePoints(run, 100).map((p) => p.y)).toEqual([0, 20, 60, 100]);
    expect(sharePoints(run, 200).map((p) => p.y)).toEqual([0, 10, 30, 50]);
  });
  it('never passes 100 and gives nothing for an empty total', () => {
    expect(sharePoints(run, 50).map((p) => p.y)).toEqual([0, 40, 100, 100]);
    expect(sharePoints(run, 0)).toEqual([]);
  });
});

describe('crossingX', () => {
  it('is the first position that reaches the share', () => {
    expect(crossingX(sharePoints(run, 100), 50)).toBe(40);
    expect(crossingX(sharePoints(run, 100), 90)).toBe(90);
  });
  it('is null when the line never gets there', () => {
    expect(crossingX(sharePoints(run, 400), 50)).toBeNull();
  });
});

describe('typicalCrossing', () => {
  it('averages the cycles that got there, to a whole day', () => {
    const early = sharePoints(run, 100);
    const late = sharePoints(
      run.map((p) => ({ x: p.x + 11, y: p.y })),
      100,
    );
    expect(typicalCrossing([early, late], 50)).toBe(46);
  });
  it('skips a cycle that never reached it, and is null with none', () => {
    expect(typicalCrossing([sharePoints(run, 100), sharePoints(run, 400)], 50)).toBe(40);
    expect(typicalCrossing([], 50)).toBeNull();
  });
});
