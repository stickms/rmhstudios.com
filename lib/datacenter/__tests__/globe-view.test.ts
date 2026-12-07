import { describe, expect, it } from 'vitest';
import { CAMPUSES } from '../campuses';
import {
  ORBIT_VIEW,
  altitudeKm,
  buildStages,
  lonLatToVec,
  posterPoint,
  ringRadius,
  scaledDist,
  seatFor,
  viewAt,
} from '../globe-view';

describe('the globe descent', () => {
  const stages = buildStages();

  it('starts in orbit and visits every campus once, largest first', () => {
    expect(stages[0]!.kind).toBe('orbit');
    const campuses = stages.filter((s) => s.kind === 'campus').map((s) => s.campus!.id);
    expect(campuses).toEqual(['ash-01', 'dub-02', 'fra-03', 'sin-01', 'pdx-01', 'gru-01']);
    expect(new Set(campuses).size).toBe(CAMPUSES.length);
  });

  it('a story stop stays over the campus before it and pulls back', () => {
    stages.forEach((s, i) => {
      if (s.kind !== 'story') return;
      const before = stages[i - 1]!;
      expect(s.campus!.id).toBe(before.campus!.id);
      expect(s.view.dist).toBeGreaterThan(before.view.dist);
    });
  });

  it('the camera is exactly the stop at an integer stage and between the stops otherwise', () => {
    const first = viewAt(stages, 0);
    expect(first.lon).toBeCloseTo(ORBIT_VIEW.lon, 6);
    expect(first.lat).toBeCloseTo(ORBIT_VIEW.lat, 6);
    expect(first.dist).toBeCloseTo(ORBIT_VIEW.dist, 6);
    const mid = viewAt(stages, 0.5);
    expect(mid.dist).toBeGreaterThan(stages[1]!.view.dist);
    expect(mid.dist).toBeLessThan(ORBIT_VIEW.dist);
    expect(viewAt(stages, -3)).toEqual(viewAt(stages, 0));
  });
});

describe('the globe maths the poster shares with the shader', () => {
  it('lonLatToVec is a unit vector with +Z at lon 0, lat 0 and +Y at the north pole', () => {
    expect(lonLatToVec(0, 0)).toEqual([0, 0, 1]);
    const [x, y, z] = lonLatToVec(0, 90);
    expect(x).toBeCloseTo(0);
    expect(y).toBeCloseTo(1);
    expect(z).toBeCloseTo(0);
    expect(Math.hypot(...lonLatToVec(37, -12))).toBeCloseTo(1);
  });

  it('a campus ring grows with the square root of its megawatts', () => {
    expect(ringRadius(62)).toBeGreaterThan(ringRadius(8));
    expect(ringRadius(0)).toBeCloseTo(0.016);
  });

  it('the orbit poster shows the north American and European campuses and hides the far side', () => {
    const aspect = 16 / 9;
    for (const code of ['ASH-01', 'DUB-02', 'PDX-01'])
      expect(posterPoint(code, ORBIT_VIEW, aspect), code).not.toBeNull();
    expect(posterPoint('SIN-01', ORBIT_VIEW, aspect)).toBeNull();
    expect(posterPoint('nope', ORBIT_VIEW, aspect)).toBeNull();
  });

  it('seats the globe beside the caption on a wide viewport and above it on a tall one, and backs off on tall', () => {
    expect(seatFor(16 / 9)).toEqual({ x: 0.17, y: 0 });
    expect(seatFor(0.5)).toEqual({ x: 0, y: 0.2 });
    expect(scaledDist(4, 16 / 9)).toBe(4);
    expect(scaledDist(4, 0.5)).toBeGreaterThan(4);
  });

  it('prints altitude above the surface in 10 km steps', () => {
    expect(altitudeKm(1)).toBe(0);
    expect(altitudeKm(2) % 10).toBe(0);
  });
});
