/**
 * The flyover's curves (Sprint 16 Wave 0; REF-F10, REF-F14): the transition's rise and fade and the bend's
 * exponential curl are exact at their ends, monotonic between, and clamp outside 0..1.
 */
import { describe, expect, it } from 'vitest';
import { FADE_UNTIL, RISE_FROM, SHARPNESS, SHARPNESS_PHONE } from '../constants';
import { easeInOutCubic, easeOutCubic, expCurl, fade, remap, rise } from '../curves';

const steps = (n: number) => Array.from({ length: n + 1 }, (_, i) => i / n);

function monotonic(f: (t: number) => number): boolean {
  let last = -Infinity;
  for (const t of steps(200)) {
    const v = f(t);
    if (v < last - 1e-12) return false;
    last = v;
  }
  return true;
}

describe('easing', () => {
  it('easeInOutCubic and easeOutCubic run 0 to 1, monotonically, and clamp', () => {
    for (const f of [easeInOutCubic, easeOutCubic]) {
      expect(f(0)).toBe(0);
      expect(f(1)).toBe(1);
      expect(f(-1)).toBe(0);
      expect(f(2)).toBe(1);
      expect(monotonic(f)).toBe(true);
    }
    expect(easeInOutCubic(0.5)).toBeCloseTo(0.5, 12);
    expect(easeOutCubic(0.5)).toBeCloseTo(0.875, 12);
  });

  it('remap clamps and handles an empty span', () => {
    expect(remap(0.5, 0, 1)).toBe(0.5);
    expect(remap(-1, 0, 1)).toBe(0);
    expect(remap(3, 0, 1)).toBe(1);
    expect(remap(0.675, 0.35, 1)).toBeCloseTo(0.5, 12);
    expect(remap(0.2, 0.5, 0.5)).toBe(0);
    expect(remap(0.7, 0.5, 0.5)).toBe(1);
  });
});

describe('rise and fade (REF-F10)', () => {
  it('rise is 0 until t = RISE_FROM (0.35), then rises to 1 at t = 1', () => {
    expect(RISE_FROM).toBe(0.35);
    for (const t of steps(100).filter((t) => t <= 0.35)) expect(rise(t)).toBe(0);
    expect(rise(0.36)).toBeGreaterThan(0);
    expect(rise(1)).toBe(1);
    expect(monotonic(rise)).toBe(true);
  });

  it('fade reaches 1 at t = 1/3 and stays there', () => {
    expect(FADE_UNTIL).toBeCloseTo(1 / 3, 15);
    expect(fade(0)).toBe(0);
    expect(fade(1 / 6)).toBeCloseTo(0.5, 12);
    expect(fade(1 / 3)).toBe(1);
    for (const t of steps(100).filter((t) => t >= 1 / 3)) expect(fade(t)).toBe(1);
    expect(monotonic(fade)).toBe(true);
  });
});

describe('expCurl (REF-F14)', () => {
  it('expCurl(0) = 0 and expCurl(1) = 1, at the desktop and the phone sharpness', () => {
    for (const s of [SHARPNESS, SHARPNESS_PHONE]) {
      expect(expCurl(0, s)).toBe(0);
      expect(expCurl(1, s)).toBeCloseTo(1, 14);
      expect(monotonic((u) => expCurl(u, s))).toBe(true);
    }
    expect(expCurl(0)).toBe(0);
    expect(expCurl(1)).toBeCloseTo(1, 14);
  });

  it('is the exponential (e^(S·u) − 1) / (e^S − 1), and clamps u', () => {
    const u = 0.4;
    expect(expCurl(u)).toBeCloseTo((Math.exp(SHARPNESS * u) - 1) / (Math.exp(SHARPNESS) - 1), 14);
    // Convex: most of the curl is at the far end.
    expect(expCurl(0.5)).toBeLessThan(0.1);
    expect(expCurl(-1)).toBe(0);
    expect(expCurl(2)).toBe(1);
    expect(expCurl(0.3, 0)).toBeCloseTo(0.3, 14);
  });
});
