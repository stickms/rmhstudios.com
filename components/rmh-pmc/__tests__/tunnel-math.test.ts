// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { streakCount, STREAKS_DESKTOP, STREAKS_PHONE, tunnelState } from '../motion/webgl/tunnel-math';
import type { TunnelState } from '../motion/webgl/tunnel-math';

const at = (p: number): TunnelState => tunnelState(p, { progress: 0, speed: 0, fade: 0, copy: 0 });

describe('tunnelState', () => {
  it('starts still, bright and silent', () => {
    expect(at(0)).toEqual({ progress: 0, speed: 0, fade: 1, copy: 0 });
  });
  it('builds the rush until 62% and never slows before it', () => {
    let last = -1;
    for (let p = 0; p <= 0.62; p += 0.02) {
      const s = at(p).speed;
      expect(s).toBeGreaterThanOrEqual(last);
      last = s;
    }
    expect(at(0.62).speed).toBeCloseTo(1, 1);
  });
  it('fades the streaks to a faint residue and brings the closing copy up as they go', () => {
    expect(at(1).fade).toBeCloseTo(0.07, 5);
    expect(at(1).copy).toBe(1);
    expect(at(0.5).copy).toBe(0);
    expect(at(0.84).copy).toBe(1);
    expect(at(0.84).fade).toBeLessThan(0.3);
    expect(at(0.84).fade).toBeGreaterThan(at(0.9).fade);
  });
  it('eases the speed off at the end so the copy lands on a calm screen', () => {
    expect(at(1).speed).toBeLessThan(at(0.8).speed * 0.2);
  });
  it('clamps and tolerates nonsense progress', () => {
    expect(at(-2)).toEqual(at(0));
    expect(at(7)).toEqual(at(1));
    expect(at(Number.NaN).progress).toBe(0);
  });
  it('writes into the object it is given', () => {
    const out = { progress: 0, speed: 0, fade: 0, copy: 0 };
    expect(tunnelState(0.3, out)).toBe(out);
  });
});

describe('streakCount', () => {
  it('uses fewer streaks on phones', () => {
    expect(streakCount(false)).toBe(STREAKS_DESKTOP);
    expect(streakCount(true)).toBe(STREAKS_PHONE);
    expect(STREAKS_PHONE).toBeLessThan(STREAKS_DESKTOP);
  });
});
