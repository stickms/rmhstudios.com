import { describe, expect, it } from 'vitest';
import { assignParts, buildSchedule, entryPoint, scheduleLength } from '../build-math';
import { parseColor, parseRgb } from '../color';
import { cameraAt, nearestSection, planeAt, planeOpacity, progressFor } from '../flythrough-math';
import { coverScale, lissajous, trailDecay, trailSize } from '../webgl/liquid-math';
import { streakCount, STREAKS_DESKTOP, STREAKS_PHONE, tunnelState } from '../webgl/tunnel-math';

describe('agentic build choreography', () => {
  const agents = [{ name: 'Ada' }, { name: 'Brunel' }, { name: 'Curie' }];

  it('gives named parts to their agent and deals the rest evenly', () => {
    expect(assignParts(['', '', '', '', '', ''], agents)).toEqual([0, 1, 2, 0, 1, 2]);
    expect(assignParts(['curie', null, 'ADA', undefined], agents)).toEqual([2, 1, 0, 0]);
    expect(assignParts(['Nobody'], agents)).toEqual([0]);
    expect(assignParts(['x', 'y'], [])).toEqual([-1, -1]);
  });

  it('schedules each agent sequentially, staggered, in document order', () => {
    const steps = buildSchedule([0, 1, 0, 1], 2, { travel: 1, work: 1, stagger: 0.5, maxTotal: 100 });
    expect(steps.map((s) => [s.agent, s.part, s.depart, s.arrive, s.done])).toEqual([
      [0, 0, 0, 1, 2],
      [1, 1, 0.5, 1.5, 2.5],
      [0, 2, 2, 3, 4],
      [1, 3, 2.5, 3.5, 4.5],
    ]);
    expect(scheduleLength(steps)).toBe(4.5);
  });

  it('squeezes a long build into the cap', () => {
    const many = Array.from({ length: 30 }, (_, i) => i % 3);
    const steps = buildSchedule(many, 3, { maxTotal: 4 });
    expect(scheduleLength(steps)).toBeLessThanOrEqual(4 + 1e-9);
    expect(steps).toHaveLength(30);
  });

  it('skips unassigned parts', () => {
    expect(buildSchedule([-1, 5], 2)).toEqual([]);
  });

  it('enters from just outside every side', () => {
    const w = 800;
    const h = 600;
    const pts = [0, 1, 2, 3].map((i) => entryPoint(i, 4, w, h));
    expect(pts[0]!.x).toBeLessThan(0);
    expect(pts[1]!.x).toBeGreaterThan(w);
    expect(pts[2]!.y).toBeGreaterThan(h);
    expect(pts[3]!.y).toBeLessThan(0);
    for (const p of pts) {
      const insideX = p.x >= 0 && p.x <= w;
      const insideY = p.y >= 0 && p.y <= h;
      expect(insideX && insideY).toBe(false);
    }
  });
});

describe('flythrough camera', () => {
  const o = { depth: 1000, spread: 200 };
  it('hangs sections down the axis, alternating sides and mirrored in RTL', () => {
    expect(planeAt(0, o)).toEqual({ x: 0, y: 0, z: -0, ry: -0 });
    expect(planeAt(1, o).x).toBe(-200);
    expect(planeAt(2, o).x).toBe(200);
    expect(planeAt(1, o, -1).x).toBe(200);
    expect(planeAt(3, o).z).toBe(-3000);
  });

  it('stands square in front of each section at its progress', () => {
    const n = 5;
    for (let i = 0; i < n; i++) {
      const cam = cameraAt(progressFor(i, n), n, o);
      const p = planeAt(i, o);
      expect(cam.x).toBeCloseTo(p.x, 9);
      expect(cam.z + p.z).toBeCloseTo(0, 9);
      expect(nearestSection(cam.at, n)).toBe(i);
    }
  });

  it('moves steadily along Z and never overshoots', () => {
    let prev = -1;
    for (let p = 0; p <= 1; p += 0.01) {
      const cam = cameraAt(p, 4, o);
      expect(cam.z).toBeGreaterThanOrEqual(prev);
      prev = cam.z;
    }
    expect(cameraAt(2, 4, o).z).toBe(3000);
    expect(cameraAt(Number.NaN, 4, o).z).toBe(0);
  });

  it('fades planes into the distance and away fast once passed', () => {
    expect(planeOpacity(0, 1000)).toBe(1);
    expect(planeOpacity(-1000, 1000)).toBe(1);
    expect(planeOpacity(-3000, 1000)).toBeLessThan(1);
    expect(planeOpacity(-100000, 1000)).toBe(0.12);
    expect(planeOpacity(450, 1000)).toBeCloseTo(0, 9);
  });

  it('maps a section to progress', () => {
    expect(progressFor(0, 1)).toBe(0);
    expect(progressFor(2, 5)).toBe(0.5);
    expect(progressFor(9, 5)).toBe(1);
  });
});

describe('colour parsing', () => {
  it('reads hex in all four lengths', () => {
    expect(parseColor('#fff')).toEqual([1, 1, 1, 1]);
    expect(parseColor('#00000080')[3]).toBeCloseTo(128 / 255, 9);
    expect(parseRgb('#c8a24a')).toEqual([200 / 255, 162 / 255, 74 / 255]);
    expect(parseColor('#f008')).toEqual([1, 0, 0, 136 / 255]);
  });
  it('reads rgb() in comma and space syntax, with percentages and alpha', () => {
    expect(parseColor('rgb(255, 0, 0)')).toEqual([1, 0, 0, 1]);
    expect(parseColor('rgb(0 255 0 / 50%)')).toEqual([0, 1, 0, 0.5]);
    expect(parseColor('rgba(100%, 0%, 0%, 0.25)')).toEqual([1, 0, 0, 0.25]);
  });
  it('falls back on anything else', () => {
    expect(parseColor('gold', [0.5, 0.5, 0.5, 1])).toEqual([0.5, 0.5, 0.5, 1]);
    expect(parseColor('#12')).toEqual([0, 0, 0, 1]);
    expect(parseColor('rgb(1)')).toEqual([0, 0, 0, 1]);
    expect(parseColor('transparent')).toEqual([0, 0, 0, 0]);
  });
});

describe('liquid and tunnel maths', () => {
  it('decays the trail to 5% after the decay time at any frame rate', () => {
    let a = 1;
    for (let i = 0; i < 72; i++) a *= trailDecay(1 / 60, 1.2);
    expect(a).toBeCloseTo(0.05, 6);
    let b = 1;
    for (let i = 0; i < 36; i++) b *= trailDecay(1 / 30, 1.2);
    expect(b).toBeCloseTo(a, 9);
    expect(Number.isFinite(trailDecay(1 / 60, 0))).toBe(true);
  });
  it('keeps the drift inside the frame', () => {
    const p = { x: 0, y: 0 };
    for (let t = 0; t < 100; t += 0.37) {
      lissajous(t, p);
      expect(p.x).toBeGreaterThan(0.1);
      expect(p.x).toBeLessThan(0.9);
      expect(p.y).toBeGreaterThan(0.1);
      expect(p.y).toBeLessThan(0.9);
    }
  });
  it('sizes the trail at half the host, capped, smaller on phones', () => {
    expect(trailSize(1000, 500, false)).toEqual({ w: 500, h: 250 });
    expect(trailSize(4000, 2000, false).w).toBe(768);
    expect(trailSize(390, 800, true).h).toBe(240);
    expect(trailSize(0, 0, false)).toEqual({ w: 16, h: 16 });
  });
  it('covers like object-fit: cover', () => {
    expect(coverScale(2, 1)).toEqual({ x: 1, y: 0.5 });
    expect(coverScale(0.5, 1)).toEqual({ x: 0.5, y: 1 });
    expect(coverScale(Number.NaN, 1)).toEqual({ x: 1, y: 1 });
  });
  it('runs the tunnel from rush to resolve', () => {
    const s = { progress: 0, speed: 0, fade: 1, copy: 0 };
    tunnelState(0, s);
    expect(s.copy).toBe(0);
    tunnelState(0.62, s);
    expect(s.speed).toBeCloseTo(1, 6);
    tunnelState(1, s);
    expect(s.copy).toBe(1);
    expect(s.fade).toBeCloseTo(0.07, 6);
    expect(tunnelState(Number.NaN, s).progress).toBe(0);
  });
  it('scales the streak count by density within bounds', () => {
    expect(streakCount(false)).toBe(STREAKS_DESKTOP);
    expect(streakCount(true)).toBe(STREAKS_PHONE);
    expect(streakCount(false, 10)).toBe(STREAKS_DESKTOP * 2);
    expect(streakCount(false, 0)).toBe(STREAKS_DESKTOP * 0.25);
  });
});
