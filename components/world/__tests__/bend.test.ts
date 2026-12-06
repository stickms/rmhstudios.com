// @vitest-environment node
/**
 * The scroll that bends the page into the world (components/world/bend.ts, docs/world.md "Scroll bends the page"):
 * one track for scroll input, the spring that follows it, the fade where the page and the world cross, and each tile's
 * staggered rise.
 */
import { describe, expect, it } from 'vitest';
import { BEND_RANGE, bendOf, FADE_TO, fadeOf, MOVE_FROM, rowOf, settle, spring, trackOf, travel } from '../bend';

describe('the track: the bend, then the page', () => {
  it('the bend fills over BEND_RANGE px and the page stays where it was taken until MOVE_FROM of it', () => {
    expect(bendOf(0)).toBe(0);
    expect(bendOf(BEND_RANGE / 2)).toBe(0.5);
    expect(bendOf(BEND_RANGE)).toBe(1);
    expect(bendOf(5 * BEND_RANGE)).toBe(1);
    expect(rowOf(0)).toBe(0);
    expect(rowOf(MOVE_FROM * BEND_RANGE)).toBe(0);
  });
  it('the page then eases in, with no jump in its speed, and moves one for one once the bend is full', () => {
    const v0 = MOVE_FROM * BEND_RANGE;
    const speed = (v: number) => rowOf(v + 0.01) - rowOf(v - 0.01);
    expect(speed(v0)).toBeCloseTo(0, 4);
    expect(speed(BEND_RANGE)).toBeCloseTo(0.02, 4);
    for (let v = v0; v < BEND_RANGE + 50; v += 1) expect(Math.abs(speed(v + 1) - speed(v))).toBeLessThan(0.0004);
    expect(rowOf(BEND_RANGE + 300) - rowOf(BEND_RANGE)).toBeCloseTo(300, 9);
  });
  it('trackOf finds the place on the track for a page offset', () => {
    for (const off of [1, 20, 60, 99, 100, 250, 1000]) expect(rowOf(trackOf(off))).toBeCloseTo(off, 6);
    expect(trackOf(0)).toBe(MOVE_FROM * BEND_RANGE);
  });
  it('scrolling back and forth over the bend returns to the same place: flat where it was taken, no drift', () => {
    let v = 0;
    for (const d of [37, 120, -80, 333, -410, 15, -15, 260, -600]) v = travel(v, d, 4000);
    expect(v).toBe(0);
    expect(bendOf(v)).toBe(0);
    expect(rowOf(v)).toBe(0);
  });
  it('never goes before flat or past the page\'s end', () => {
    expect(travel(10, -50, 4000)).toBe(0);
    expect(travel(3990, 50, 4000)).toBe(4000);
  });
});

describe('spring', () => {
  it('is critically damped: reaches its target without overshoot, at any frame rate', () => {
    for (const dt of [1 / 240, 1 / 60, 1 / 20]) {
      let x = 0;
      let v = 0;
      let max = 0;
      for (let t = 0; t < 1; t += dt) {
        [x, v] = spring(x, v, 1, 70, dt);
        max = Math.max(max, x);
      }
      expect(max).toBeLessThanOrEqual(1 + 1e-9);
      expect(x).toBeCloseTo(1, 6);
    }
  });
  it('trails a steady input by about 2/w: a frame or two at the trackpad speed', () => {
    const w = 70;
    const dt = 1 / 60;
    const speed = 1.2; // the bend in a second: 600 px/s of scroll
    let x = 0;
    let v = 0;
    let to = 0;
    for (let i = 0; i < 40; i++) {
      to += speed * dt;
      [x, v] = spring(x, v, to, w, dt);
    }
    const lagFrames = (to - x) / speed / dt;
    expect(lagFrames).toBeGreaterThan(1);
    expect(lagFrames).toBeLessThan(2);
  });
});

describe('fade and rise', () => {
  it('the world is invisible on the flat page, and opaque once the bend is under way', () => {
    expect(fadeOf(0)).toBe(0);
    expect(fadeOf(FADE_TO)).toBe(1);
    expect(fadeOf(1)).toBe(1);
    expect(fadeOf(FADE_TO / 2)).toBeCloseTo(0.5, 6);
  });
  it('tiles rise from flat to full, the far ones first and the one under the reader last', () => {
    expect(settle(0, 0)).toBe(0);
    expect(settle(1, 0)).toBeCloseTo(1, 10);
    expect(settle(1, 1)).toBeCloseTo(1, 10);
    expect(settle(0.3, 1)).toBe(0);
    expect(settle(0.5, 0)).toBeGreaterThan(settle(0.5, 0.5));
    expect(settle(0.5, 0.5)).toBeGreaterThan(settle(0.5, 1));
  });
  it('settles softly: rises without a dip, goes at most 2% over, and never falls back below full', () => {
    let last = 0;
    let max = 0;
    for (let q = 0; q <= 1.0001; q += 0.01) {
      const r = settle(q, 0.5);
      if (max < 1) expect(r).toBeGreaterThanOrEqual(last - 1e-9);
      else expect(r).toBeGreaterThanOrEqual(1 - 1e-9);
      max = Math.max(max, r);
      last = r;
    }
    expect(max).toBeLessThan(1.02);
  });
});
