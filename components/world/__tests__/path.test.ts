// @vitest-environment node
/**
 * The world's path (components/world/path.ts, docs/world.md "The path wanders"): drawn from its seed alone, straight at
 * the start, turning at most 135 degrees at a time through eased turns, at a constant speed, never over itself.
 */
import { describe, expect, it } from 'vitest';
import { APART, makePath, MAX_TURN, STEP, type PathOptions } from '../path';

const H = 800;
const opts = (seed: number): PathOptions => ({ seed, start: 2000, startBand: 680, band: 480, view: H });
const walk = (seed: number, stretches: number) => {
  const path = makePath(opts(seed));
  while (path.stretches.length < stretches) path.ensure(path.stretches.length ? path.stretches.at(-1)!.a0 + path.stretches.at(-1)!.length + 1 : 3000);
  return path;
};

describe('the path', () => {
  it('is drawn from its seed alone: the same seed lays the same path, another seed another', () => {
    const a = walk(7, 12);
    const b = walk(7, 12);
    const c = walk(8, 12);
    const end = a.stretches.at(-1)!.a0;
    for (let s = 0; s < end; s += 97) expect(b.at(s)).toEqual(a.at(s));
    expect(c.stretches.map((s) => s.to)).not.toEqual(a.stretches.map((s) => s.to));
  });
  it('runs straight down the page until its start, and on for a viewport past it', () => {
    const p = walk(3, 2);
    for (const s of [-500, 0, 1200, 2000, 2000 + H - STEP]) expect(p.at(s)).toMatchObject({ x: 0, r: s, heading: 0 });
    expect(p.stretches[0].a0).toBeGreaterThanOrEqual(2000 + H - 1e-6);
  });
  it('heads in the eight directions, turning at most 135 degrees, and never on the spot', () => {
    for (let seed = 1; seed <= 10; seed++) {
      for (const s of walk(seed, 40).stretches) {
        const turn = Math.abs(s.to - s.from);
        expect(turn).toBeGreaterThan(0.1);
        expect(turn).toBeLessThanOrEqual(MAX_TURN + 1e-9);
        expect(((s.to / (Math.PI / 4)) % 1 + 1) % 1).toBeCloseTo(0, 9);
      }
    }
  });
  it('never runs over itself, across 200 stretches for 50 seeds', { timeout: 120_000 }, () => {
    for (let seed = 1; seed <= 50; seed++) {
      const p = walk(seed, 200);
      const end = p.stretches.at(-1)!.a0 + p.stretches.at(-1)!.length;
      const pts: [number, number, number][] = [];
      for (let a = 0; a <= end; a += 64) {
        const q = p.at(a);
        pts.push([q.x, q.r, a]);
      }
      // Bucketed, as two points closer than their two widths are in the same or a neighbouring bucket.
      const cell = 2 * 680;
      const grid = new Map<string, [number, number, number][]>();
      for (const q of pts) {
        const k = `${Math.floor(q[0] / cell)},${Math.floor(q[1] / cell)}`;
        (grid.get(k) ?? grid.set(k, []).get(k)!).push(q);
      }
      let worst = Infinity;
      for (const [x, r, a] of pts) {
        for (let i = -1; i <= 1; i++) {
          for (let j = -1; j <= 1; j++) {
            for (const [x2, r2, a2] of grid.get(`${Math.floor(x / cell) + i},${Math.floor(r / cell) + j}`) ?? []) {
              if (a - a2 < APART * 680) continue;
              worst = Math.min(worst, Math.hypot(x - x2, r - r2) - p.widthAt(a) - p.widthAt(a2));
            }
          }
        }
      }
      // Sampled 4x coarser than the generator checks: allow the chord between samples.
      expect(worst, `seed ${seed}`).toBeGreaterThan(-64);
    }
  });
  it('moves one pixel of arc per pixel, and its curvature eases with no jump at a join', () => {
    const p = walk(11, 20);
    const end = p.stretches.at(-1)!.a0;
    let worstSpeed = 0;
    let worstJerk = 0;
    let prevK = 0;
    for (let a = 2000; a < end; a += 4) {
      const q0 = p.at(a);
      const q1 = p.at(a + 4);
      worstSpeed = Math.max(worstSpeed, Math.abs(Math.hypot(q1.x - q0.x, q1.r - q0.r) / 4 - 1));
      const k = (q1.heading - q0.heading) / 4;
      worstJerk = Math.max(worstJerk, Math.abs(k - prevK));
      prevK = k;
    }
    expect(worstSpeed).toBeLessThan(0.002);
    // Curvature changes by less than a thousandth of a radian per px between 4px samples: no corner anywhere.
    expect(worstJerk).toBeLessThan(1e-4);
  });
});
