// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';

vi.mock('../tape/gsap', () => ({ gsap: { ticker: { add: vi.fn(), remove: vi.fn() } } }));

const { stepLean, leanTarget, LEAN_FULL_SPEED } = await import('../journey/deals/useLean');

const run = (target: (i: number) => number, steps: number, dt = 16) => {
  let s = { x: 0, v: 0 };
  const xs: number[] = [];
  for (let i = 0; i < steps; i++) {
    s = stepLean(s, target(i), dt);
    xs.push(s.x);
  }
  return { s, xs };
};

describe('leanTarget', () => {
  it('is 1 at the full speed, in screens per second, and clamps', () => {
    expect(leanTarget(LEAN_FULL_SPEED * 1000, 1000, 1000)).toBeCloseTo(1, 6);
    expect(leanTarget(5000, 1000, 100)).toBe(1);
    expect(leanTarget(-5000, 1000, 100)).toBe(-1);
    expect(leanTarget(0, 1000, 16)).toBe(0);
    expect(leanTarget(10, 0, 16)).toBe(0);
    expect(leanTarget(10, 1000, 0)).toBe(0);
  });
});

describe('stepLean', () => {
  it('settles to 0 once the target is 0 and stays there', () => {
    const lead = run(() => 1, 60);
    const { s } = (() => {
      let st = lead.s;
      for (let i = 0; i < 240; i++) st = stepLean(st, 0, 16);
      return { s: st };
    })();
    expect(Math.abs(s.x)).toBeLessThan(0.001);
    expect(Math.abs(s.v)).toBeLessThan(0.001);
  });
  it('overshoots a little and never leaves [-1.2, 1.2]', () => {
    const { xs } = run(() => 1, 200);
    expect(Math.max(...xs)).toBeGreaterThan(1);
    for (const target of [1, -1, 5, -5]) {
      const r = run(() => target, 300, 100);
      for (const x of r.xs) expect(Math.abs(x)).toBeLessThanOrEqual(1.2);
    }
  });
  it('reverses sign when the direction reverses', () => {
    const fwd = run(() => 1, 40);
    expect(fwd.s.x).toBeGreaterThan(0.5);
    let s = fwd.s;
    for (let i = 0; i < 60; i++) s = stepLean(s, -1, 16);
    expect(s.x).toBeLessThan(-0.5);
  });
  it('caps dt at 32ms, so a long frame is no more than two short ones', () => {
    const a = stepLean({ x: 0, v: 0 }, 1, 500);
    const b = stepLean({ x: 0, v: 0 }, 1, 32);
    expect(a).toEqual(b);
  });
});

describe('useLean source', () => {
  const src = readFileSync(new URL('../journey/deals/useLean.ts', import.meta.url), 'utf8');
  it('takes its frames from gsap.ticker, never a hand-written requestAnimationFrame', () => {
    expect(src).not.toContain('requestAnimationFrame');
    expect(src).toContain('gsap.ticker.add');
    expect(src).toContain('gsap.ticker.remove');
  });
  it('writes --rc-lean on each slip of the chapter and never on the chapter, and lets go at 0.004 and 0.02', () => {
    expect(src).toContain("querySelectorAll<HTMLElement>('.rc-deals-slip')");
    expect(src).toContain("slip.style.setProperty('--rc-lean', value)");
    expect(src).toContain("slip.style.removeProperty('--rc-lean')");
    expect(src).not.toMatch(/[^.]el!?\.style/);
    expect(src).toContain('const SETTLED_X = 0.004;');
    expect(src).toContain('const SETTLED_V = 0.02;');
    expect(src).toContain('const QUIET_MS = 120;');
  });
  it('runs only for a fine pointer and finds the scroller by its attribute', () => {
    expect(src).toContain('(pointer: fine)');
    expect(src).toContain('[data-rc-scroller]');
  });
});
