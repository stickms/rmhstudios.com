import { describe, expect, it } from 'vitest';
import {
  CU_BASE_FRICTION,
  CU_HOUSE_CENTER,
  CU_LAUNCH_X,
  CU_LAUNCH_Y,
  CU_MAX_ANGLE,
  CU_MAX_LAUNCH_SPEED,
  CU_RESTITUTION,
  CU_STONE_RADIUS,
  CU_STOP_THRESHOLD,
  CU_SWEPT_FRICTION,
  CU_SWEEP_THRESHOLD,
  CU_TICK_MS,
  CU_WIDTH,
  advanceSlide,
  inSweepZone,
  interpolateStones,
  interpolationFactor,
  isSweeping,
  launchStone,
  previewPath,
  pruneStrokes,
  replaySlide,
  restingStone,
  round1,
  startSlide,
  stepWorld,
  sweptAt,
  type Slide,
  type Stone,
  type SweepRun,
} from '../physics';

function run(slide: Slide, swept: (tick: number) => boolean = () => false): Slide {
  while (!slide.done) advanceSlide(slide, swept(slide.tick + 1));
  return slide;
}

describe('launching', () => {
  it('goes straight up at the launch point, at power times the top speed', () => {
    const s = launchStone(0, 1);
    expect(s.x).toBe(CU_LAUNCH_X);
    expect(s.y).toBe(CU_LAUNCH_Y);
    expect(s.vx).toBeCloseTo(0, 9);
    expect(s.vy).toBeCloseTo(-CU_MAX_LAUNCH_SPEED, 9);
    expect(launchStone(0, 0.4).vy).toBeCloseTo(-0.4 * CU_MAX_LAUNCH_SPEED, 9);
  });

  it('clamps the angle to 30 degrees either side and the power to 0..1', () => {
    const wide = launchStone(Math.PI / 2, 1);
    const edge = launchStone(CU_MAX_ANGLE, 1);
    expect(wide.vx).toBeCloseTo(edge.vx, 9);
    expect(wide.vy).toBeCloseTo(edge.vy, 9);
    expect(launchStone(-CU_MAX_ANGLE, 1).vx).toBeLessThan(0);
    expect(launchStone(0, 7).vy).toBeCloseTo(-CU_MAX_LAUNCH_SPEED, 9);
    expect(launchStone(0, -3).moving).toBe(false);
  });

  it('a throw with no power does not move', () => {
    const s = launchStone(0.1, 0);
    expect(s.moving).toBe(false);
    expect([s.vx, s.vy]).toEqual([0, 0]);
  });
});

describe('friction to a stop', () => {
  it('multiplies the speed by 0.98 each tick and stops under 0.1 px a tick', () => {
    const slide = startSlide([], 0, 0.6);
    const v0 = Math.abs(slide.stones[0]!.vy);
    advanceSlide(slide, false);
    expect(Math.abs(slide.stones[0]!.vy)).toBeCloseTo(v0 * CU_BASE_FRICTION, 9);

    run(slide);
    const stone = slide.stones[0]!;
    expect(stone.moving).toBe(false);
    // It stopped because the speed fell under the threshold, after about ln(0.1/v0)/ln(0.98) ticks
    const expectedTicks = Math.ceil(Math.log(CU_STOP_THRESHOLD / v0) / Math.log(CU_BASE_FRICTION));
    expect(Math.abs(slide.tick - expectedTicks)).toBeLessThanOrEqual(1);
    // ... and the distance it covered is the geometric series
    const travelled = CU_LAUNCH_Y - stone.y;
    const series = (v0 * CU_BASE_FRICTION * (1 - CU_BASE_FRICTION ** (slide.tick - 1))) / (1 - CU_BASE_FRICTION);
    expect(travelled).toBeCloseTo(series, 0);
  });

  it('a medium throw ends in the house, a full-power one slides off the top, a feeble one stays in the launch zone', () => {
    const medium = run(startSlide([], 0, 0.6)).stones[0]!;
    expect(medium.inPlay).toBe(true);
    expect(Math.hypot(medium.x - CU_HOUSE_CENTER.x, medium.y - CU_HOUSE_CENTER.y)).toBeLessThan(100);

    const hard = run(startSlide([], 0, 1)).stones[0]!;
    expect(hard.inPlay).toBe(false);

    const feeble = run(startSlide([], 0, 0.05)).stones[0]!;
    expect(feeble.y).toBeGreaterThan(500);
    expect(feeble.inPlay).toBe(false);
  });

  it('a throw with no power is over at once and out of play', () => {
    const slide = startSlide([], 0, 0);
    expect(slide.done).toBe(true);
    expect(slide.stones[0]!.inPlay).toBe(false);
  });

  it('never runs longer than the tick limit', () => {
    // A swept stone would travel for ever; the slide still ends
    const slide = run(startSlide([], 0, 0.3), () => true);
    expect(slide.done).toBe(true);
    expect(slide.tick).toBeLessThanOrEqual(600);
  });
});

describe('the walls', () => {
  it('bounces off a side wall: the sideways velocity flips and the stone stays on the sheet', () => {
    const stones: Stone[] = [{ x: CU_STONE_RADIUS + 1, y: 300, vx: -5, vy: -1, moving: true, inPlay: true }];
    stepWorld(stones, -1);
    const s = stones[0]!;
    expect(s.x).toBeGreaterThanOrEqual(CU_STONE_RADIUS);
    expect(s.vx).toBeGreaterThan(0);

    const right: Stone[] = [{ x: CU_WIDTH - CU_STONE_RADIUS - 1, y: 300, vx: 5, vy: -1, moving: true, inPlay: true }];
    stepWorld(right, -1);
    expect(right[0]!.x).toBeLessThanOrEqual(CU_WIDTH - CU_STONE_RADIUS);
    expect(right[0]!.vx).toBeLessThan(0);
  });

  it('keeps a wide throw on the sheet for its whole slide', () => {
    const slide = startSlide([], CU_MAX_ANGLE, 0.8);
    while (!slide.done) {
      advanceSlide(slide, false);
      const s = slide.stones[0]!;
      expect(s.x).toBeGreaterThanOrEqual(CU_STONE_RADIUS - 1e-9);
      expect(s.x).toBeLessThanOrEqual(CU_WIDTH - CU_STONE_RADIUS + 1e-9);
    }
  });

  it('puts a stone out of play when it slides past the top edge', () => {
    const stones: Stone[] = [{ x: 200, y: 3, vx: 0, vy: -9, moving: true, inPlay: true }];
    const result = stepWorld(stones, -1);
    expect(stones[0]!.inPlay).toBe(false);
    expect(stones[0]!.moving).toBe(false);
    expect(result.leftRink).toEqual([0]);
  });
});

describe('collisions', () => {
  it('a head-on hit sends the target off at 0.85 of the speed and leaves the hitter at 0.15, so they part at 0.7 of it', () => {
    // The mover is 14 px short of the target after its own step: they overlap
    const stones: Stone[] = [{ x: 200, y: 324, vx: 0, vy: -10, moving: true, inPlay: true }, restingStone(200, 300)];
    const result = stepWorld(stones, -1);
    expect(result.collisions).toEqual([[0, 1]]);
    const [hitter, target] = stones as [Stone, Stone];
    const speed = 10 * CU_BASE_FRICTION;
    // Along the line of centres (vertical): separation speed = restitution * approach speed
    expect(target.vy - hitter.vy).toBeCloseTo(-CU_RESTITUTION * speed, 9);
    expect(target.vy).toBeCloseTo(-0.85 * speed, 9);
    expect(hitter.vy).toBeCloseTo(-0.15 * speed, 9);
    // Momentum is shared, not created: the target moves, the hitter keeps a little
    expect(target.moving).toBe(true);
    // The overlap is resolved
    expect(Math.hypot(target.x - hitter.x, target.y - hitter.y)).toBeGreaterThanOrEqual(2 * CU_STONE_RADIUS - 1e-9);
  });

  it("a glancing hit sends the target along the line of centres, not the mover's heading", () => {
    const stones: Stone[] = [{ x: 190, y: 322, vx: 0, vy: -10, moving: true, inPlay: true }, restingStone(200, 300)];
    stepWorld(stones, -1);
    const target = stones[1]!;
    // Pushed to the right and up
    expect(target.vx).toBeGreaterThan(0);
    expect(target.vy).toBeLessThan(0);
  });

  it('two stones that are apart do not collide and a resting pair is left alone', () => {
    const stones: Stone[] = [restingStone(100, 300), restingStone(110, 300)];
    expect(stepWorld(stones, -1).collisions).toEqual([]);
    expect(stones[0]!.x).toBe(100);
    expect(stones[1]!.x).toBe(110);
  });

  it('knocks a resting stone out of the house with a hard throw', () => {
    const resting = [restingStone(200, 100)];
    const slide = run(startSlide(resting, 0, 0.75));
    // The target left its place and the stones never overlap at the end
    expect(slide.stones[0]!.y).not.toBe(100);
    const [a, b] = slide.stones as [Stone, Stone];
    if (a.inPlay && b.inPlay) {
      expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeGreaterThanOrEqual(2 * CU_STONE_RADIUS - 1e-6);
    }
  });
});

describe('sweeping', () => {
  it('lets a stone travel much further with the swept friction than without', () => {
    const plain = run(startSlide([], 0, 0.5)).stones[0]!;
    const swept = run(startSlide([], 0, 0.5), () => true).stones[0]!;
    expect(CU_SWEPT_FRICTION).toBeGreaterThan(CU_BASE_FRICTION);
    expect(swept.y).toBeLessThan(plain.y - 50);
  });

  it('carries a stone that would have stopped short into the house', () => {
    const distance = (s: Stone) => Math.hypot(s.x - CU_HOUSE_CENTER.x, s.y - CU_HOUSE_CENTER.y);
    // Power 0.4 stops about 60 px short of the house's edge...
    const plain = run(startSlide([], 0, 0.4)).stones[0]!;
    expect(distance(plain)).toBeGreaterThan(100);
    // ... and 30 ticks of sweeping early in the slide carry it in
    const runs: SweepRun[] = [[10, 40]];
    const carried = run(startSlide([], 0, 0.4), (tick) => sweptAt(runs, tick)).stones[0]!;
    expect(carried.inPlay).toBe(true);
    expect(distance(carried)).toBeLessThan(100);
    expect(carried.y).toBeLessThan(plain.y);
  });

  it('applies the swept friction only to the thrown stone and only on the ticks it is swept', () => {
    const slide = startSlide([], 0, 0.5);
    const v0 = Math.abs(slide.stones[0]!.vy);
    advanceSlide(slide, true);
    expect(Math.abs(slide.stones[0]!.vy)).toBeCloseTo(v0 * CU_SWEPT_FRICTION, 9);
    const v1 = Math.abs(slide.stones[0]!.vy);
    advanceSlide(slide, false);
    expect(Math.abs(slide.stones[0]!.vy)).toBeCloseTo(v1 * CU_BASE_FRICTION, 9);
  });

  it('counts six strokes in 500 ms and no fewer, and forgets the old ones', () => {
    const at = (n: number, from = 0, gap = 50) => Array.from({ length: n }, (_, i) => from + i * gap);
    expect(CU_SWEEP_THRESHOLD).toBe(6);
    expect(isSweeping(at(5), 250)).toBe(false);
    expect(isSweeping(at(6), 250)).toBe(true);
    // The same six, but the first has fallen out of the window
    expect(isSweeping(at(6), 550)).toBe(false);
    expect(pruneStrokes([0, 101, 600], 600)).toEqual([101, 600]);
    // The window is open at its far end: a stroke exactly 500 ms old is out
    expect(pruneStrokes([100], 600)).toEqual([]);
    expect(pruneStrokes([100], 50)).toEqual([]);
  });

  it('counts a stroke only in front of the stone and within 60 px', () => {
    const stone = { x: 200, y: 300, vx: 0, vy: -5 };
    expect(inSweepZone(stone, 200, 270)).toBe(true);
    expect(inSweepZone(stone, 200, 240.5)).toBe(true);
    expect(inSweepZone(stone, 200, 230)).toBe(false);
    expect(inSweepZone(stone, 200, 330)).toBe(false);
    expect(inSweepZone(stone, 260, 300)).toBe(true);
    expect(inSweepZone(stone, 200, 300)).toBe(true);
    expect(inSweepZone({ ...stone, vx: 0, vy: 0 }, 200, 270)).toBe(false);
  });
});

describe('determinism', () => {
  it('the same throw ends in exactly the same place every time', () => {
    const resting = [restingStone(205, 120), restingStone(150, 90)];
    const a = replaySlide(resting, 0.12, 0.66);
    const b = replaySlide(resting, 0.12, 0.66);
    expect(b.stones).toEqual(a.stones);
    expect(b.tick).toBe(a.tick);
  });

  it('a throw with sweeping replays from its logged runs to the same stop as the live loop', () => {
    const resting = [restingStone(190, 110)];
    const runs: SweepRun[] = [
      [40, 55],
      [80, 120],
    ];
    const live = startSlide(resting, -0.08, 0.58);
    while (!live.done) advanceSlide(live, sweptAt(runs, live.tick + 1));
    const replay = replaySlide(resting, -0.08, 0.58, runs);
    expect(replay.stones).toEqual(live.stones);
    expect(round1(replay.stones[1]!.x)).toBe(round1(live.stones[1]!.x));
  });

  it('does not change the stones it was given', () => {
    const resting = [restingStone(200, 100)];
    const before = JSON.stringify(resting);
    replaySlide(resting, 0, 0.7);
    expect(JSON.stringify(resting)).toBe(before);
  });

  it('ticks are 33 ms', () => {
    expect(CU_TICK_MS).toBe(33);
  });
});

describe('the client helpers', () => {
  it('previews the first share of the path and never beyond where the stone would stop', () => {
    const { points, stop } = previewPath(0, 0.6);
    expect(points[0]).toEqual([CU_LAUNCH_X, CU_LAUNCH_Y]);
    expect(points.length).toBeGreaterThan(2);
    const last = points[points.length - 1]!;
    expect(last[1]).toBeGreaterThan(stop[1]);
    // About 40% of the way
    const whole = CU_LAUNCH_Y - stop[1];
    expect((CU_LAUNCH_Y - last[1]) / whole).toBeLessThan(0.41);
    expect((CU_LAUNCH_Y - last[1]) / whole).toBeGreaterThan(0.3);
  });

  it('a preview with no power is just the launch point', () => {
    expect(previewPath(0, 0).points).toHaveLength(1);
  });

  it('interpolates linearly between two broadcasts and clamps', () => {
    expect(interpolationFactor(100, 200, 150)).toBe(0.5);
    expect(interpolationFactor(100, 200, 50)).toBe(0);
    expect(interpolationFactor(100, 200, 900)).toBe(1);
    expect(interpolationFactor(100, 100, 100)).toBe(1);
    const mid = interpolateStones(
      [
        [0, 0],
        [10, 10],
      ],
      [
        [10, 20],
        [10, 10],
        [5, 5],
      ],
      0.5,
    );
    expect(mid).toEqual([
      [5, 10],
      [10, 10],
      [5, 5],
    ]);
  });
});
