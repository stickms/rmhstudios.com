// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { BEND_RANGE, FADE_TO, settleDelta, SETTLE_IDLE_MS, travel } from '../bend';
import { Fling, FLING_MAX, FLING_MIN, FLING_TAU, flingReach, flingStep, Gesture, isTap, pressCaught, TAP_SLOP, Velocity } from '../touch';

/** A steady drag: `n` moves of `step` px, one every `every` ms from `t0`. */
const steady = (v: Velocity, n: number, step: number, every = 16, t0 = 0) => {
  for (let i = 1; i <= n; i++) v.add(step, t0 + i * every);
  return t0 + n * every;
};

describe('the tap threshold', () => {
  it('a touch that stays within TAP_SLOP of where it went down taps', () => {
    expect(isTap(0, 0, 80)).toBe(true);
    expect(isTap(6, -7, 120)).toBe(true);
    expect(TAP_SLOP).toBeGreaterThanOrEqual(8);
    expect(TAP_SLOP).toBeLessThanOrEqual(10);
  });
  it('a drag never taps, even one that comes back to where it began', () => {
    expect(isTap(0, TAP_SLOP + 1, 100)).toBe(false);
    expect(isTap(8, 8, 100)).toBe(false);
  });
  it('a long-press is not a tap', () => expect(isTap(0, 0, 900)).toBe(false));
});

describe('the release velocity', () => {
  it('a steady drag of 10 px every 16 ms releases at 625 px/s', () => {
    const v = new Velocity();
    const end = steady(v, 20, 10);
    expect(v.release(end + 4)).toBeCloseTo(625, 0);
  });
  it('reads the end of the drag, not its start', () => {
    const v = new Velocity();
    let t = steady(v, 20, 2);
    t = steady(v, 8, 20, 16, t);
    expect(v.release(t)).toBeCloseTo(1250, 0);
  });
  it('a finger that rested before lifting does not fling', () => {
    const v = new Velocity();
    const end = steady(v, 20, 10);
    expect(v.release(end + 200)).toBe(0);
  });
  it('a drag up the page releases negative, and the speed is capped', () => {
    const v = new Velocity();
    const end = steady(v, 10, -10);
    expect(v.release(end)).toBeLessThan(0);
    const w = new Velocity();
    expect(w.release(steady(w, 10, 500))).toBe(FLING_MAX);
  });
  it('too few moves to tell release at 0', () => {
    const v = new Velocity();
    v.add(30, 10);
    expect(v.release(12)).toBe(0);
  });
});

describe('the fling', () => {
  it('decays exponentially with a time constant of about 325 ms, the same at any frame rate', () => {
    expect(FLING_TAU).toBeCloseTo(0.325, 3);
    const [d, v] = flingStep(1000, FLING_TAU);
    expect(v).toBeCloseTo(1000 / Math.E, 6);
    expect(d).toBeCloseTo(1000 * FLING_TAU * (1 - 1 / Math.E), 6);
    // Two half steps land where one whole step does.
    const [d1, v1] = flingStep(1000, 0.05);
    const [d2, v2] = flingStep(v1, 0.05);
    const [d3, v3] = flingStep(1000, 0.1);
    expect(d1 + d2).toBeCloseTo(d3, 9);
    expect(v2).toBeCloseTo(v3, 9);
  });
  it('carries about v·τ in all, and stops once slower than FLING_MIN', () => {
    const f = new Fling();
    f.start(2000);
    let sum = 0;
    let n = 0;
    while (f.active && n++ < 1000) sum += f.step(1 / 60);
    expect(f.active).toBe(false);
    expect(sum).toBeGreaterThan(flingReach(2000) - FLING_MIN * FLING_TAU - 1);
    expect(sum).toBeLessThanOrEqual(flingReach(2000));
    expect(n / 60).toBeGreaterThan(1);
    expect(n / 60).toBeLessThan(2);
  });
  it('a slow release does not fling', () => {
    const f = new Fling();
    f.start(FLING_MIN / 2);
    expect(f.active).toBe(false);
    expect(f.step(1 / 60)).toBe(0);
  });
  it('a new touch catches it at once', () => {
    const f = new Fling();
    f.start(3000);
    f.step(1 / 60);
    f.stop();
    expect(f.active).toBe(false);
    expect(f.step(1 / 60)).toBe(0);
  });
  it('a fling up through the bend stops at flat, where the world hands back, and never carries past it', () => {
    // The engine's own step (`Gesture.carry`): each frame the fling moves the track, which never goes below 0 (flat).
    const g = new Gesture();
    steady(g.velocity, 8, -48);
    g.release(8 * 16);
    expect(g.fling.active).toBe(true);
    let track = BEND_RANGE * 0.8;
    const seen: number[] = [];
    for (let i = 0; i < 200 && g.fling.active; i++) {
      g.carry(1 / 60, track, (d) => (track = travel(track, d, 10_000)));
      seen.push(track);
    }
    expect(track).toBe(0);
    expect(g.fling.active).toBe(false);
    // Monotonic down to flat: no bounce back up.
    for (let i = 1; i < seen.length; i++) expect(seen[i]).toBeLessThanOrEqual(seen[i - 1]);
  });
  it('a frame with no time gone moves nothing and does not spend it', () => {
    const g = new Gesture();
    g.fling.start(3000);
    let moved = 0;
    g.carry(0, 700, (d) => 700 + (moved += d));
    expect(moved).toBe(0);
    expect(g.fling.active).toBe(true);
  });
  it('at the end of the page, where the track no longer moves, it is spent too', () => {
    const g = new Gesture();
    g.fling.start(3000);
    g.carry(1 / 60, 700, () => 700);
    expect(g.fling.active).toBe(false);
  });
});

describe('the hand on the world (Gesture, as the engine keeps it)', () => {
  // What the engine's frame asks of it; the frame itself, moving the track by what `settle` returns, is driven through
  // `createWorld` in engine.test.ts.
  it('a short drag released slowly inside the fade settles back to flat once the reader has stopped', () => {
    const g = new Gesture();
    let track = 0;
    // 10 px up the screen over a long, slow drag (under half the fade): no fling.
    for (let i = 1; i <= 5; i++) {
      g.drag(2, i * 100);
      track = travel(track, 2, 10_000);
      g.moved(i * 100);
    }
    expect(track).toBe(10);
    expect(track).toBeLessThan((FADE_TO * BEND_RANGE) / 2);
    // Held, it never settles, however long the finger rests.
    expect(g.settle(5000, track)).toBe(0);
    g.release(600);
    expect(g.fling.active).toBe(false);
    // Not before SETTLE_IDLE_MS, then to flat.
    expect(g.settle(500 + SETTLE_IDLE_MS, track)).toBe(0);
    expect(g.settle(501 + SETTLE_IDLE_MS, track)).toBe(-track);
  });
  it('past half the fade it settles on to the full bend', () => {
    const g = new Gesture();
    const track = 0.75 * FADE_TO * BEND_RANGE;
    g.moved(0);
    expect(g.settle(SETTLE_IDLE_MS + 1, track)).toBe(settleDelta(track));
    expect(track + g.settle(SETTLE_IDLE_MS + 1, track)).toBe(BEND_RANGE);
  });
  it('a cancelled touch lets go with no fling, and the bend settles', () => {
    const g = new Gesture();
    steady(g.velocity, 8, 48);
    g.held = true;
    g.release(8 * 16, true);
    expect(g.held).toBe(false);
    expect(g.fling.active).toBe(false);
    expect(g.settle(10_000, 10)).toBe(-10);
  });
  it('a touch that catches a fling, or the page still gliding, is never a tap', () => {
    const g = new Gesture();
    g.fling.start(3000);
    g.grab();
    expect(g.fling.active).toBe(false);
    expect(g.caught).toBe(true);
    expect(g.held).toBe(true);
    g.release(100);
    g.grab(true);
    expect(g.caught).toBe(true);
    g.release(200);
    g.grab(false);
    expect(g.caught).toBe(false);
  });
  it('a press that caught the world moving is not a tap for a finger or a pen; a mouse click always is', () => {
    expect(pressCaught('touch', true, false, false)).toBe(true);
    expect(pressCaught('pen', false, true, false)).toBe(true);
    expect(pressCaught('touch', false, false, true)).toBe(true);
    expect(pressCaught('touch', false, false, false)).toBe(false);
    expect(pressCaught('mouse', true, true, true)).toBe(false);
  });
});
