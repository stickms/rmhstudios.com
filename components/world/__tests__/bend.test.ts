// @vitest-environment node
/**
 * The scroll that bends the page into the world (components/world/bend.ts, docs/world.md "Scroll bends the page"):
 * one track for scroll input, the spring that follows it, the fade where the page and the world cross, and each tile's
 * staggered rise.
 */
import { describe, expect, it } from 'vitest';
import { BEND_RANGE, bendOf, FADE_TO, fadeOf, INK_TO, inkOf, MOVE_FROM, rowOf, settle, settleDelta, SETTLE_IDLE_MS, spring, stillFadeOf, trackOf, travel } from '../bend';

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

describe('a world opened on the clock', () => {
  it('scrolls back to flat at the row it opened at: the page moves only past the full bend', () => {
    const anchor = 1200;
    let v = BEND_RANGE;
    const rows: number[] = [];
    for (const d of [...Array(30).fill(10), ...Array(90).fill(-10)]) {
      v = travel(v, d, 4000);
      rows.push(anchor + rowOf(v, BEND_RANGE, false));
    }
    expect(rows[29]).toBe(anchor + 300);
    expect(v).toBe(0);
    expect(rows.at(-1)).toBe(anchor);
    // Every row while the bend comes undone is the row it opened at.
    for (let w = 0; w <= BEND_RANGE; w += 25) expect(rowOf(w, BEND_RANGE, false)).toBe(0);
  });
  it('inverts like the gliding track', () => {
    for (const o of [0, 1, 50, 900]) expect(rowOf(trackOf(o, BEND_RANGE, false), BEND_RANGE, false)).toBeCloseTo(o, 6);
    expect(trackOf(0, BEND_RANGE, false)).toBe(BEND_RANGE);
  });
});

describe('fade and rise', () => {
  it('the world is invisible on the flat page, and opaque once the bend is under way', () => {
    expect(fadeOf(0)).toBe(0);
    expect(fadeOf(FADE_TO)).toBe(1);
    expect(fadeOf(1)).toBe(1);
    expect(fadeOf(FADE_TO / 2)).toBeCloseTo(0.5, 6);
  });
  it("never shows the page's text and the world's together: the faces' text comes in only once the page is covered", () => {
    let worst = 0;
    for (let p = 0; p <= 1.0001; p += 0.001) {
      // The page's text shows where the world does not; the world's where it does, as far as its ink is in.
      const page = 1 - fadeOf(p);
      const world = fadeOf(p) * inkOf(p);
      worst = Math.max(worst, Math.min(page, world));
    }
    expect(worst).toBe(0);
    expect(inkOf(FADE_TO)).toBe(0);
    expect(inkOf(INK_TO)).toBe(1);
    for (let f = 0; f <= 1.0001; f += 0.01) {
      const [layer, ink] = stillFadeOf(f);
      expect(Math.min(1 - layer, layer * ink)).toBe(0);
    }
    expect(stillFadeOf(1)).toEqual([1, 1]);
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

describe('a bend left inside the fade settles (settleDelta)', () => {
  const fade = FADE_TO * BEND_RANGE;
  it('goes back to flat from under half the fade, on to the full bend from there', () => {
    expect(settleDelta(1)).toBe(-1);
    expect(settleDelta(fade / 2 - 1)).toBe(-(fade / 2 - 1));
    expect(settleDelta(fade / 2)).toBe(BEND_RANGE - fade / 2);
    expect(settleDelta(fade - 1)).toBe(BEND_RANGE - fade + 1);
    // Either way the page ends out of the see-through middle: flat (no world) or full (the world's text in).
    expect(fadeOf(bendOf(1 + settleDelta(1)))).toBe(0);
    expect(inkOf(bendOf(fade - 1 + settleDelta(fade - 1)))).toBe(1);
  });
  it('leaves a flat page, and any bend past the fade, where it is', () => {
    for (const t of [0, -5, fade, fade + 1, BEND_RANGE, 3 * BEND_RANGE]) expect(settleDelta(t)).toBe(0);
  });
  it('waits for a pause of about a quarter second', () => expect(SETTLE_IDLE_MS).toBe(250));
});
