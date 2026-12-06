// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { BEND_RANGE, travel } from '../bend';
import { Fling, FLING_MAX, FLING_MIN, FLING_TAU, flingReach, flingStep, isTap, TAP_SLOP, Velocity } from '../touch';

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
    // As the engine runs it: each frame the fling moves the track, which never goes below 0 (flat); at 0 it is spent.
    const f = new Fling();
    f.start(-3000);
    let track = BEND_RANGE * 0.8;
    const seen: number[] = [];
    for (let i = 0; i < 200 && f.active; i++) {
      const was = track;
      track = travel(track, f.step(1 / 60), 10_000);
      seen.push(track);
      if (track === was || track <= 0) f.stop();
    }
    expect(track).toBe(0);
    expect(f.active).toBe(false);
    // Monotonic down to flat: no bounce back up.
    for (let i = 1; i < seen.length; i++) expect(seen[i]).toBeLessThanOrEqual(seen[i - 1]);
  });
});
