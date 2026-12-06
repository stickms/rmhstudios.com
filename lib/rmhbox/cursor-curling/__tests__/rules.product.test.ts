import { describe, expect, it } from 'vitest';
import {
  CU_CLOSEST_BONUS,
  broomCredit,
  computeAwards,
  countTakeouts,
  emptyStats,
  endsToPlay,
  placeScores,
  pointsOf,
  scoreEnd,
  stoneZone,
  throwOrder,
  zoneOf,
  type AwardStats,
} from '../rules';
import { restingStone } from '../physics';
import { CURSOR_CURLING_SETTINGS, CC_RATE_LIMIT_KEYS } from '../settings';
import { CursorCurlingSettingsSchema, SweepSchema, ThrowStoneSchema } from '../schemas';
import { aimFromPull, frameDuration, isStale, movingAfter } from '../motion';

/** A point `d` px from the button along the rink's length. */
const at = (d: number) => ({ x: 200, y: 100 + d });

describe('ring scoring', () => {
  it.each([
    [0, 'button', 100],
    [15, 'button', 100],
    [15.01, 'inner', 60],
    [40, 'inner', 60],
    [40.5, 'outer', 30],
    [70, 'outer', 30],
    [70.5, 'house', 10],
    [100, 'house', 10],
    [100.1, 'out', 0],
    [400, 'out', 0],
  ] as const)('a stone %f px from the button is %s and scores %i', (distance, zone, points) => {
    expect(zoneOf(distance)).toBe(zone);
    expect(pointsOf(zoneOf(distance))).toBe(points);
  });

  it('a stone out of play is out whatever its position', () => {
    expect(stoneZone({ ...at(0), inPlay: false })).toBe('out');
    expect(stoneZone({ ...at(0), inPlay: true })).toBe('button');
  });
});

describe('scoring an end', () => {
  it('gives each stone its ring and the closest in the house 50 more', () => {
    const scored = scoreEnd([
      { userId: 'a', ...at(30), inPlay: true },
      { userId: 'b', ...at(10), inPlay: true },
      { userId: 'c', ...at(90), inPlay: true },
      { userId: 'd', ...at(250), inPlay: true },
    ]);
    const by = Object.fromEntries(scored.map((s) => [s.userId, s]));
    expect(by.a).toMatchObject({ zone: 'inner', ringPoints: 60, points: 60, closest: false });
    expect(by.b).toMatchObject({ zone: 'button', ringPoints: 100, points: 100 + CU_CLOSEST_BONUS, closest: true });
    expect(by.c).toMatchObject({ zone: 'house', points: 10, closest: false });
    expect(by.d).toMatchObject({ zone: 'out', points: 0, closest: false });
    expect(by.b!.distance).toBeCloseTo(10, 9);
  });

  it('gives no bonus when nothing is in the house, and none to a stone out of play', () => {
    const scored = scoreEnd([
      { userId: 'a', ...at(150), inPlay: true },
      { userId: 'b', ...at(0), inPlay: false },
    ]);
    expect(scored.every((s) => !s.closest && s.points === 0)).toBe(true);
    expect(scoreEnd([])).toEqual([]);
  });

  it('shares the bonus between stones at exactly the same distance', () => {
    const scored = scoreEnd([
      { userId: 'a', x: 190, y: 100, inPlay: true },
      { userId: 'b', x: 210, y: 100, inPlay: true },
      { userId: 'c', x: 200, y: 150, inPlay: true },
    ]);
    expect(scored.filter((s) => s.closest).map((s) => s.userId)).toEqual(['a', 'b']);
    expect(scored[0]!.points).toBe(100 + CU_CLOSEST_BONUS);
  });

  it('a lone stone in the house is the closest', () => {
    const [only] = scoreEnd([{ userId: 'a', ...at(95), inPlay: true }]);
    expect(only).toMatchObject({ closest: true, points: 10 + CU_CLOSEST_BONUS });
  });
});

describe('placings', () => {
  it('ranks by total and lets ties share a place, skipping the next', () => {
    const placed = placeScores([
      { userId: 'a', score: 80 },
      { userId: 'b', score: 210 },
      { userId: 'c', score: 80 },
      { userId: 'd', score: 0 },
    ]);
    expect(placed.map((p) => [p.userId, p.rank])).toEqual([
      ['b', 1],
      ['a', 2],
      ['c', 2],
      ['d', 4],
    ]);
  });
});

describe('turn order and number of ends', () => {
  const seats = ['a', 'b', 'c', 'd'];

  it('throws in seat order on the first end and reverses it each end after', () => {
    expect(throwOrder(seats, 0)).toEqual(['a', 'b', 'c', 'd']);
    expect(throwOrder(seats, 1)).toEqual(['d', 'c', 'b', 'a']);
    expect(throwOrder(seats, 2)).toEqual(['a', 'b', 'c', 'd']);
  });

  it('does not change the seats it is given', () => {
    throwOrder(seats, 1);
    expect(seats).toEqual(['a', 'b', 'c', 'd']);
  });

  it("plays the host's number of ends, and two with seven or more players", () => {
    expect(endsToPlay(2, 3)).toBe(3);
    expect(endsToPlay(6, 3)).toBe(3);
    expect(endsToPlay(7, 3)).toBe(2);
    expect(endsToPlay(8, 3)).toBe(2);
    expect(endsToPlay(8, 2)).toBe(2);
    expect(endsToPlay(4, 2)).toBe(2);
  });
});

describe('takeouts and brooms', () => {
  const owners = ['a', 'b', 'c'];

  it("counts opponents' stones that were in the house and are not now", () => {
    const before = [restingStone(200, 100), restingStone(220, 120), restingStone(200, 400)];
    const after = [{ ...restingStone(200, 100), inPlay: false }, restingStone(330, 120), restingStone(200, 400)];
    expect(countTakeouts(before, after, owners, 'z')).toBe(2);
  });

  it("does not count the thrower's own stone, a stone that was never in the house or one that stayed", () => {
    const before = [restingStone(200, 100), restingStone(200, 400), restingStone(210, 110)];
    const after = [
      { ...restingStone(200, 100), inPlay: false },
      { ...restingStone(200, 400), inPlay: false },
      restingStone(215, 112),
    ];
    // a threw: a's own stone leaving does not count; b's was never in the house; c's is still in
    expect(countTakeouts(before, after, owners, 'a')).toBe(0);
  });

  it('credits sweepers only when the ring changed', () => {
    expect(broomCredit('inner', 'inner', { b: 8 })).toEqual({});
    expect(broomCredit('inner', 'out', { b: 8, c: 3, d: 0 })).toEqual({ b: 8, c: 3 });
    expect(broomCredit('out', 'house', { b: 5 })).toEqual({ b: 5 });
  });
});

describe('awards', () => {
  const stats = (entries: Record<string, Partial<AwardStats>>) =>
    new Map(Object.entries(entries).map(([id, s]) => [id, { ...emptyStats(), ...s }]));

  it('gives Button, Broom and Takeout to whoever has most of each', () => {
    const awards = computeAwards(
      stats({ a: { buttons: 2, takeouts: 1 }, b: { buttons: 1, broomStrokes: 14 }, c: { takeouts: 3 } }),
    );
    const pick = (title: string) => awards.filter((a) => a.title === title).map((a) => a.userId);
    expect(pick('Button')).toEqual(['a']);
    expect(pick('Broom')).toEqual(['b']);
    expect(pick('Takeout')).toEqual(['c']);
  });

  it('shares a tied award and gives none for nothing', () => {
    const awards = computeAwards(stats({ a: { buttons: 1 }, b: { buttons: 1 }, c: {} }));
    expect(awards.filter((a) => a.title === 'Button').map((a) => a.userId)).toEqual(['a', 'b']);
    expect(awards.filter((a) => a.title !== 'Button')).toEqual([]);
    expect(computeAwards(stats({ a: {}, b: {} }))).toEqual([]);
  });
});

describe('the inputs and settings', () => {
  it('accepts an angle and a power and nothing else', () => {
    expect(ThrowStoneSchema.safeParse({ angle: 0.2, power: 0.5 }).success).toBe(true);
    expect(ThrowStoneSchema.safeParse({ angle: 0.2, power: 1.01 }).success).toBe(false);
    expect(ThrowStoneSchema.safeParse({ angle: 2, power: 0.5 }).success).toBe(false);
    expect(ThrowStoneSchema.safeParse({ angle: Number.NaN, power: 0.5 }).success).toBe(false);
    // A client that names a position is refused, not trimmed
    expect(ThrowStoneSchema.safeParse({ angle: 0, power: 0.5, x: 200, y: 100 }).success).toBe(false);
    expect(ThrowStoneSchema.safeParse({ x: 200, y: 100 }).success).toBe(false);
  });

  it('accepts a sweep stroke on the sheet only', () => {
    expect(SweepSchema.safeParse({ x: 10, y: 20 }).success).toBe(true);
    expect(SweepSchema.safeParse({ x: -1, y: 20 }).success).toBe(false);
    expect(SweepSchema.safeParse({ x: 10, y: 601 }).success).toBe(false);
    expect(SweepSchema.safeParse({ x: 10, y: 20, vx: 5 }).success).toBe(false);
  });

  it('declares two integer settings in range and one rate-limit key per input', () => {
    expect(CURSOR_CURLING_SETTINGS.map((s) => s.key)).toEqual(['ends', 'aimSeconds']);
    const ends = CURSOR_CURLING_SETTINGS[0]!;
    expect([ends.min, ends.max, ends.default]).toEqual([2, 3, 3]);
    const aim = CURSOR_CURLING_SETTINGS[1]!;
    expect([aim.min, aim.max, aim.default]).toEqual([10, 20, 15]);
    expect(CursorCurlingSettingsSchema.safeParse({ ends: 3, aimSeconds: 15 }).success).toBe(true);
    expect(CursorCurlingSettingsSchema.safeParse({ ends: 4, aimSeconds: 15 }).success).toBe(false);
    expect(CC_RATE_LIMIT_KEYS).toEqual({ THROW_STONE: 'cc:throw', SWEEP: 'cc:sweep' });
  });
});

describe('client motion rules', () => {
  it("runs the frame loop only from a launch to the hub's stop", () => {
    let moving = false;
    moving = movingAfter(moving, 'CU_END_START');
    expect(moving).toBe(false);
    moving = movingAfter(moving, 'CU_THROWER_ACTIVE');
    expect(moving).toBe(false);
    moving = movingAfter(moving, 'CU_STONE_LAUNCHED');
    expect(moving).toBe(true);
    moving = movingAfter(moving, 'CU_STONE_POSITION');
    expect(moving).toBe(true);
    moving = movingAfter(moving, 'CU_SWEEP_ACTIVE');
    expect(moving).toBe(true);
    moving = movingAfter(moving, 'CU_STONE_STOPPED');
    expect(moving).toBe(false);
    // A pass launches nothing that moves
    expect(movingAfter(false, 'CU_STONE_LAUNCHED', true)).toBe(false);
    expect(movingAfter(true, 'CU_END_RESULTS')).toBe(false);
  });

  it('stretches a broadcast over the time since the last one, within limits, and gives up on a quiet hub', () => {
    expect(frameDuration(0, 1000)).toBe(66);
    expect(frameDuration(1000, 1070)).toBe(70);
    expect(frameDuration(1000, 1005)).toBe(40);
    expect(frameDuration(1000, 2000)).toBe(120);
    expect(isStale(1000, 3500)).toBe(false);
    expect(isStale(1000, 4100)).toBe(true);
  });

  it('turns a drag back into an aim: down and aside throws up and the other way, further is harder', () => {
    expect(aimFromPull(0, 80, 160).angle).toBeCloseTo(0, 9);
    expect(aimFromPull(0, 80, 160).power).toBe(0.5);
    const left = aimFromPull(-40, 80, 160);
    expect(left.angle).toBeGreaterThan(0);
    expect(aimFromPull(40, 80, 160).angle).toBeLessThan(0);
    expect(aimFromPull(0, 500, 160).power).toBe(1);
    // Dragging up or sideways is not a throw
    expect(aimFromPull(0, -20, 160)).toEqual({ angle: 0, power: 0 });
    expect(aimFromPull(50, 0, 160)).toEqual({ angle: 0, power: 0 });
  });
});
