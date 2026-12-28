import { describe, expect, it } from 'vitest';
import { checkInReward } from '@/lib/streaks/reward';
import { foldFor, MAX_ROLL, reachable, tornShare } from '../paper';
import { laySheet, nextMark, pilesOf } from '../piles';
import { crossing } from '../tear';

const day = (d: string) => ({ day: d, coins: 5 });

describe('piles', () => {
  it('starts a new pile after a missed day', () => {
    const days = ['2026-12-01', '2026-12-02', '2026-12-05', '2026-12-06', '2026-12-07'].map(day);
    expect(pilesOf(days, 3).map((p) => [p.days.length, p.current])).toEqual([
      [2, false],
      [3, true],
    ]);
  });

  it('keeps a run whole where a freeze covered the gap', () => {
    const days = ['2026-12-01', '2026-12-02', '2026-12-04'].map(day);
    expect(pilesOf(days, 3).map((p) => p.days.length)).toEqual([3]);
  });

  it('has no pile still growing when the streak has lapsed', () => {
    expect(pilesOf([day('2026-12-01')], 0)).toEqual([{ days: [day('2026-12-01')], current: false }]);
  });

  it('lays a sheet the same way every time', () => {
    expect(laySheet('2026-12-27', 4, 84, 7)).toEqual(laySheet('2026-12-27', 4, 84, 7));
  });

  it('names the next mark', () => {
    expect([0, 6, 7, 30, 100, 250].map(nextMark)).toEqual([7, 7, 30, 100, 200, 300]);
  });
});

describe('the sheet', () => {
  const corner = { x: 300, y: 320 };

  it('puts the pulled corner under the hand', () => {
    const hand = { x: 120, y: 210 };
    const fold = foldFor(corner, hand)!;
    const beyond = corner.x * fold.nx + corner.y * fold.ny - fold.s;
    const back = Math.PI * fold.r - beyond;
    expect(corner.x + (back - beyond) * fold.nx).toBeCloseTo(hand.x);
    expect(corner.y + (back - beyond) * fold.ny).toBeCloseTo(hand.y);
    expect(fold.r).toBeLessThanOrEqual(MAX_ROLL);
  });

  it('lies flat with no pull, and tears further the further it is pulled', () => {
    expect(foldFor(corner, corner)).toBeNull();
    const torn = [0.2, 0.7, 1.2, 1.9].map((k) =>
      tornShare(foldFor(corner, { x: corner.x - 300 * k, y: corner.y - 250 * k })!, 300),
    );
    expect(torn).toEqual([...torn].sort((a, b) => a - b));
    expect(torn[0]).toBe(0);
    expect(torn.at(-1)).toBeGreaterThan(0.5);
  });

  it('keeps the hand up and across from the corner it holds, either way round', () => {
    expect(reachable(corner, { x: 400, y: 400 }).x).toBeLessThan(corner.x);
    expect(reachable(corner, { x: 400, y: 400 }).y).toBeLessThan(corner.y);
    expect(reachable({ x: 0, y: 320 }, { x: -80, y: 320 }).x).toBeGreaterThan(0);
  });

  it('crosses from nought to one without turning back', () => {
    const at = Array.from({ length: 21 }, (_, i) => crossing(i / 20));
    expect(at[0]).toBeCloseTo(0, 2);
    expect(at[20]).toBeCloseTo(1, 2);
    expect(at).toEqual([...at].sort((a, b) => a - b));
  });
});

describe('the reward', () => {
  it('is 5 coins, 2 more for each full week, and 25 at most', () => {
    expect([1, 7, 8, 15, 24, 71, 365].map(checkInReward)).toEqual([5, 5, 7, 9, 11, 25, 25]);
  });
});
