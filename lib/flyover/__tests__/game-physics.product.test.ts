/**
 * Spine Run's physics (Sprint 16, 22, FR-1): cruise, minimum and maximum speed, braking, the steering limits, gravity and
 * the bounce, a hop clearing a hole of 2.5 radii, a bead that lands short falling in, the strip's edges, and the world's
 * bookkeeping (a box is eaten once, a node once; a hole is cleared only in the air).
 */
import { describe, expect, it } from 'vitest';
import { GAME } from '../constants';
import {
  advance,
  BEAD_R0,
  clampDt,
  GROUND_EPS,
  grow,
  HOLE_K,
  hopAirtime,
  hopVelocity,
  type Bead,
  type Input,
  newBead,
  nextSide,
  nextSpeed,
  NO_INPUT,
} from '../game/physics';
import { pushTrail, satelliteCount, TRAIL_MAX, TRAIL_STEP, travel } from '../game/sim';
import { circleHitsBox, createWorld, holeFor, wordSpans } from '../game/world';

const GROUND = 18;
const WIDE = { left: -5000, right: 5000 };
const input = (over: Partial<Input> = {}): Input => ({ ...NO_INPUT, ...over });

/** Runs `seconds` of 60 Hz frames with `pick(t)` as the input; returns the final result. */
function run(
  bead: Bead,
  seconds: number,
  pick: (t: number) => Input,
  holes: Array<{ x: number; y: number; r: number }> = [],
) {
  let b = bead;
  let t = 0;
  let captured = null as null | { x: number; y: number; r: number };
  const crossings: Array<{ cleared: boolean }> = [];
  while (t < seconds - 1e-9 && !captured) {
    const a = advance(b, pick(t), 1 / 60, WIDE, GROUND, holes);
    b = a.bead;
    captured = a.captured;
    crossings.push(...a.crossings);
    t += 1 / 60;
  }
  return { bead: b, captured, crossings };
}

describe('speed', () => {
  it('rests at the cruise speed, from either side of it', () => {
    expect(nextSpeed(GAME.cruise, input(), 1 / 60)).toBe(GAME.cruise);
    expect(nextSpeed(GAME.min, input(), 10)).toBe(GAME.cruise);
    expect(nextSpeed(GAME.max, input(), 10)).toBe(GAME.cruise);
  });
  it('climbs at the acceleration to the maximum and no further', () => {
    expect(nextSpeed(GAME.cruise, input({ faster: true }), 0.1)).toBeCloseTo(GAME.cruise + GAME.accel * 0.1, 6);
    expect(nextSpeed(GAME.cruise, input({ faster: true }), 10)).toBe(GAME.max);
  });
  it('brakes at the braking rate to the minimum and no further', () => {
    expect(nextSpeed(GAME.cruise, input({ brake: true }), 0.1)).toBeCloseTo(GAME.cruise - GAME.brake * 0.1, 6);
    expect(nextSpeed(GAME.cruise, input({ brake: true }), 10)).toBe(GAME.min);
  });
  it('lets brake win when both are held', () => {
    expect(nextSpeed(GAME.cruise, input({ faster: true, brake: true }), 0.05)).toBeLessThan(GAME.cruise);
  });
  it('carries the bead up the page at that speed', () => {
    const { bead } = run(newBead(0, 10000, GROUND), 1, () => input());
    // 60 frames at 700 px/s.
    expect(10000 - bead.y).toBeCloseTo(GAME.cruise, 0);
    const fast = run(newBead(0, 10000, GROUND), 3, () => input({ faster: true }));
    expect(fast.bead.speed).toBe(GAME.max);
  });
});

describe('steering', () => {
  it('accelerates sideways at the steering rate and stops at the side limit', () => {
    expect(nextSide(0, input({ right: true }), 0.1)).toBeCloseTo(GAME.steer * 0.1, 6);
    expect(nextSide(0, input({ right: true }), 1)).toBe(GAME.side);
    expect(nextSide(0, input({ left: true }), 1)).toBe(-GAME.side);
  });
  it('lets the sideways speed die away at the same rate with no steering, never past zero', () => {
    expect(nextSide(GAME.side, input(), 0.1)).toBeCloseTo(GAME.side - GAME.steer * 0.1, 6);
    expect(nextSide(100, input(), 1)).toBe(0);
    expect(nextSide(-100, input(), 1)).toBe(0);
  });
  it('turns round at once against the other key', () => {
    expect(nextSide(GAME.side, input({ left: true }), 0.1)).toBeCloseTo(GAME.side - GAME.steer * 0.1, 6);
  });
  it('bounces off the strip edge with the bounce factor and stays inside it', () => {
    const bounds = { left: 0, right: 200 };
    let b = newBead(150, 5000, GROUND);
    let seen = 0;
    for (let i = 0; i < 90; i += 1) {
      b = advance(b, input({ right: true }), 1 / 60, bounds, GROUND, []).bead;
      expect(b.x).toBeLessThanOrEqual(bounds.right - b.r + 1e-9);
      expect(b.x).toBeGreaterThanOrEqual(bounds.left + b.r - 1e-9);
      seen = Math.max(seen, b.x);
    }
    expect(seen).toBeCloseTo(bounds.right - BEAD_R0, 6);
  });
  it('rebounds with 0.6 of the speed it arrived with', () => {
    const bounds = { left: 0, right: 100 };
    const b = { ...newBead(100 - BEAD_R0 - 1, 5000, GROUND), vx: 500 };
    const a = advance(b, input(), 1 / 60, bounds, GROUND, []).bead;
    // One frame in: 500 px/s less the damping, then reversed at 0.6 of what it hit with.
    expect(a.vx).toBeLessThan(0);
    expect(Math.abs(a.vx)).toBeLessThanOrEqual(500 * GAME.bounce + 1e-6);
  });
});

describe('gravity and bounce', () => {
  it('rests on the ground with no hop', () => {
    const { bead } = run(newBead(0, 5000, GROUND), 0.5, () => input());
    expect(bead.z).toBe(GROUND);
    expect(bead.contact).toBe(true);
  });
  it('a hop lifts the bead and gravity brings it back, rebounding at 0.6 until it settles', () => {
    let b = newBead(0, 5000, GROUND);
    let peak = 0;
    let first: number | null = null;
    let rebounds = 0;
    let airborne = false;
    for (let i = 0; i < 240; i += 1) {
      const a = advance(b, input({ hop: i === 0 }), 1 / 60, WIDE, GROUND, []);
      b = a.bead;
      peak = Math.max(peak, b.z - GROUND);
      if (a.landed) {
        rebounds += 1;
        if (first === null) first = b.vz;
      }
      if (b.z > GROUND + GROUND_EPS) airborne = true;
    }
    expect(airborne).toBe(true);
    // The take-off velocity gives the height v^2 / 2g.
    const v = hopVelocity(BEAD_R0, GAME.cruise);
    expect(peak).toBeGreaterThan((0.8 * (v * v)) / (2 * GAME.gravity));
    // The first rebound leaves at 0.6 of the speed it landed with.
    expect(first).not.toBeNull();
    // (Landings are sampled at 60 Hz, so the speed it arrived with is within a frame of the take-off speed.)
    expect(Math.abs((first as number) / (v * GAME.bounce) - 1)).toBeLessThan(0.15);
    expect(rebounds).toBeGreaterThan(1);
    expect(b.z).toBe(GROUND);
    expect(b.vz).toBe(0);
  });
  it('takes a hop only from the ground', () => {
    let b = newBead(0, 5000, GROUND);
    b = advance(b, input({ hop: true }), 1 / 60, WIDE, GROUND, []).bead;
    const vz = b.vz;
    const again = advance(b, input({ hop: true }), 1 / 60, WIDE, GROUND, []);
    expect(again.hopped).toBe(false);
    expect(again.bead.vz).toBeLessThan(vz);
  });
  it('clamps a long frame (a hidden tab resuming) to the scheduler ceiling', () => {
    expect(clampDt(5)).toBeCloseTo(1 / 30, 9);
    expect(clampDt(-1)).toBe(0);
    expect(clampDt(Number.NaN)).toBe(0);
    const a = advance(newBead(0, 5000, GROUND), input(), 5, WIDE, GROUND, []);
    expect(5000 - a.bead.y).toBeLessThan(GAME.cruise / 30 + 1e-6);
  });
});

describe('holes', () => {
  const r = BEAD_R0;
  const R = holeFor(r);
  it('is 2.5 radii wide', () => {
    expect(HOLE_K).toBe(2.5);
    expect(R).toBe(2.5 * r);
  });
  it('takes a bead that rolls into it', () => {
    const hole = { x: 0, y: 9000, r: R };
    const out = run(newBead(0, 10000, GROUND), 3, () => input(), [hole]);
    expect(out.captured).toEqual(hole);
  });
  it('lets a bead in the air over its middle fly on, and counts the crossing as cleared', () => {
    const hole = { x: 0, y: 9000, r: R };
    // Hop with the hole `d` ahead so that the landing is past it: the hop carries the bead speed x airtime.
    const speed = GAME.cruise;
    const carry = speed * hopAirtime(r, speed);
    const start = hole.y + carry / 2;
    const out = run(newBead(0, start, GROUND), 1, (t) => input({ hop: t < 1 / 60 }), [hole]);
    expect(out.captured).toBeNull();
    expect(out.crossings).toEqual([expect.objectContaining({ cleared: true })]);
    expect(out.bead.y).toBeLessThan(hole.y);
  });
  it('clears a hole of 2.5 radii at every size of bead and every speed from cruise up', () => {
    for (const size of [BEAD_R0, BEAD_R0 * 2, BEAD_R0 * GAME.maxGrow]) {
      for (const speed of [GAME.cruise, 1000, GAME.max]) {
        const hole = { x: 0, y: 9000, r: holeFor(size) };
        const carry = speed * hopAirtime(size, speed);
        // The widest hole the hop must clear is its diameter, with the reference's margin.
        expect(carry).toBeGreaterThanOrEqual(GAME.hop * 2 * hole.r - 1e-6);
        const b = { ...newBead(0, hole.y + carry / 2, GROUND, size), speed };
        const out = run(b, 0.5, (t) => input({ hop: t < 1 / 60, faster: speed > GAME.cruise }), [hole]);
        expect(out.captured, `size ${size} speed ${speed}`).toBeNull();
      }
    }
  });
  it('takes a bead that lands short of it and rolls in', () => {
    const hole = { x: 0, y: 8500, r: R };
    // A hop made far too early lands well before the hole, and the bead rolls on into it.
    const out = run(newBead(0, 10000, GROUND), 4, (t) => input({ hop: t < 1 / 60 }), [hole]);
    expect(out.captured).toEqual(hole);
  });
  it('takes a bead that lands inside the disc', () => {
    const hole = { x: 0, y: 9000, r: R };
    const carry = GAME.cruise * hopAirtime(r, GAME.cruise);
    const out = run(newBead(0, hole.y + carry, GROUND), 1, (t) => input({ hop: t < 1 / 60 }), [hole]);
    expect(out.captured).toEqual(hole);
  });
  it('lets a bead beside the disc pass without a cleared jump', () => {
    const hole = { x: 0, y: 9000, r: R };
    const out = run(newBead(R + r + 2, 10000, GROUND), 2, () => input(), [hole]);
    expect(out.captured).toBeNull();
    expect(out.crossings).toEqual([expect.objectContaining({ cleared: false })]);
  });
  it('is not skipped by the fastest bead in the longest frame', () => {
    const hole = { x: 0, y: 9990, r: R };
    const b = { ...newBead(0, 10000, GROUND), speed: GAME.max };
    const out = run(b, 0.2, () => input({ faster: true }), [hole]);
    expect(out.captured).toEqual(hole);
  });
});

describe('growth', () => {
  it('grows by the share it is given, capped at 3.5 times the start and at a sixth of the view (a third of its height across)', () => {
    expect(grow(BEAD_R0, GAME.eatWord, 900)).toBeCloseTo(BEAD_R0 * 1.035, 9);
    expect(grow(BEAD_R0, GAME.eatNode, 900)).toBeCloseTo(BEAD_R0 * 1.05, 9);
    let r = BEAD_R0;
    for (let i = 0; i < 500; i += 1) r = grow(r, GAME.eatNode, 900);
    expect(r).toBeCloseTo(BEAD_R0 * GAME.maxGrow, 9);
    let small = BEAD_R0;
    for (let i = 0; i < 500; i += 1) small = grow(small, GAME.eatNode, 20);
    expect(small).toBeCloseTo(BEAD_R0, 9);
  });
});

describe('the world', () => {
  const rect = { x: 0, y: 100, w: 400, h: 20 };
  it('hits a box only when the circle touches it', () => {
    const box = { x: 10, y: 100, w: 30, h: 10 };
    expect(circleHitsBox(25, 105, 1, box)).toBe(true);
    expect(circleHitsBox(25, 130, 5, box)).toBe(false);
    expect(circleHitsBox(25, 114, 5, box)).toBe(true);
  });
  it('eats a word once and counts it', () => {
    const w = createWorld({ left: 0, right: 400 });
    const row = w.addRow(1, rect, [
      { x: 10, y: 100, w: 30, h: 10 },
      { x: 100, y: 100, w: 30, h: 10 },
    ]);
    expect(w.tally().wordsSeen).toBe(2);
    expect(w.eatWords(20, 105, 6)).toBe(1);
    expect(w.eatWords(20, 105, 6)).toBe(0);
    expect(row.version).toBe(1);
    expect(w.tally().wordsEaten).toBe(1);
    // A row measured again is the same row and is not counted twice.
    w.addRow(1, rect, [{ x: 1, y: 1, w: 1, h: 1 }]);
    expect(w.tally().wordsSeen).toBe(2);
  });
  it('keeps a dropped row in the totals', () => {
    const w = createWorld({ left: 0, right: 400 });
    w.addRow(1, rect, [{ x: 10, y: 100, w: 30, h: 10 }]);
    w.eatWords(20, 105, 6);
    w.dropRow(1);
    expect(w.tally()).toMatchObject({ wordsSeen: 1, wordsEaten: 1 });
  });
  it('counts only the nodes the bead can reach, each once, and eats those it touches', () => {
    const w = createWorld({ left: 100, right: 500 });
    w.seeNodes([
      { id: 'a', x: 200, y: 300, r: 4 },
      { id: 'b', x: 900, y: 300, r: 4 },
    ]);
    w.seeNodes([{ id: 'a', x: 200, y: 300, r: 4 }]);
    expect(w.tally().nodesSeen).toBe(1);
    expect(w.eatNodes(200, 330, 6)).toHaveLength(0);
    expect(w.eatNodes(200, 305, 6)).toHaveLength(1);
    expect(w.eatNodes(200, 305, 6)).toHaveLength(0);
    expect(w.tally()).toMatchObject({ nodesSeen: 1, nodesEaten: 1 });
  });
  it('counts a hole when the bead passes it and a jump only when it flew over', () => {
    const w = createWorld({ left: 0, right: 400 });
    const a = w.addHole(200, 900, 15);
    const b = w.addHole(200, 700, 15);
    w.noteCrossing(a, false);
    w.noteCrossing(a, true);
    w.noteCrossing(b, true);
    expect(w.tally()).toMatchObject({ holes: 2, jumps: 1 });
  });
  it('splits words by the locale, and by whitespace without Intl.Segmenter', () => {
    expect(wordSpans('Hello brave world', 'en')).toEqual([
      [0, 5],
      [6, 11],
      [12, 17],
    ]);
    expect(wordSpans('', 'en')).toEqual([]);
  });
});

describe('a frame of real time (sim.travel)', () => {
  // A column of words 20 px apart straight up the bead's path, one box per word.
  const column = (w: ReturnType<typeof createWorld>, from: number, to: number) => {
    const boxes: Array<{ x: number; y: number; w: number; h: number }> = [];
    for (let y = from; y > to; y -= 20) boxes.push({ x: 195, y, w: 10, h: 10 });
    w.addRow(1, { x: 0, y: to, w: 400, h: from - to }, boxes);
    return boxes.length;
  };

  it('moves the bead as far in one long frame as in many short ones: real time, not the clamped 1/30 s', () => {
    const one = travel(newBead(200, 5000, GROUND), input(), 0.5, WIDE, createWorld(WIDE), 800, 0).bead;
    let many = newBead(200, 5000, GROUND);
    const w = createWorld(WIDE);
    for (let i = 0; i < 30; i += 1) many = travel(many, input(), 1 / 60, WIDE, w, 800, 0).bead;
    expect(5000 - one.y).toBeCloseTo(GAME.cruise * 0.5, 0);
    expect(one.y).toBeCloseTo(many.y, 3);
  });

  it('eats every word on the way in a slow frame, not only those at its last spot', () => {
    const w = createWorld({ left: 0, right: 400 });
    // 350 px of words ahead of the bead: one half-second frame at cruise covers all of them.
    const placed = column(w, 4990, 4640);
    const out = travel(newBead(200, 5000, GROUND), input(), 0.5, { left: 0, right: 400 }, w, 800, 0);
    expect(out.words).toBe(placed);
    expect(w.tally().wordsEaten).toBe(placed);
  });

  it('meets a hole inside a long frame, and stops at it', () => {
    const w = createWorld(WIDE);
    w.addHole(200, 4800, holeFor(BEAD_R0));
    const out = travel(newBead(200, 5000, GROUND), input(), 0.5, WIDE, w, 800, 0);
    expect(out.captured).toBe(true);
    expect(out.bead.y).toBeGreaterThan(4800 - holeFor(BEAD_R0));
  });

  it('stops at the finish row', () => {
    const out = travel(newBead(200, 300, GROUND), input(), 0.5, WIDE, createWorld(WIDE), 800, 100);
    expect(out.bead.y).toBeLessThanOrEqual(100);
    expect(out.bead.y).toBeGreaterThan(100 - GAME.cruise / 30);
  });
});

describe('the trail (sim.pushTrail)', () => {
  it('adds a point every TRAIL_STEP px and drops the points further behind than the keep line', () => {
    let t = pushTrail([], 100, 1000, 2000);
    t = pushTrail(t, 100, 1000 - TRAIL_STEP / 2, 2000);
    expect(t).toHaveLength(1);
    for (let y = 1000 - TRAIL_STEP; y >= 600; y -= TRAIL_STEP) t = pushTrail(t, 100, y, y + 200);
    expect(t[t.length - 1]!.y).toBe(600);
    expect(t.every((p) => p.y <= 800)).toBe(true);
  });
  it('never holds more than TRAIL_MAX points', () => {
    let t: ReturnType<typeof pushTrail> = [];
    for (let i = 0; i < TRAIL_MAX * 3; i += 1) t = pushTrail(t, 100, 100000 - i * TRAIL_STEP, Infinity);
    expect(t).toHaveLength(TRAIL_MAX);
  });
});

describe('the bead drawing (sim.satelliteCount)', () => {
  it('carries ten satellites at the start and multiplies them as it grows, to twenty at the cap', () => {
    expect(satelliteCount(BEAD_R0)).toBe(10);
    expect(satelliteCount(BEAD_R0 * GAME.maxGrow)).toBe(20);
    expect(satelliteCount(BEAD_R0 * 2)).toBeGreaterThan(10);
  });
});
