import { describe, expect, it } from 'vitest';
import {
  BUMP_BASIS,
  bumpBasisWorld,
  bumpTangentFrame,
  bumpWeights,
  openglNormalToTangent,
} from './bump';
import { filmicCurve } from './post';

const dot = (a: ArrayLike<number>, b: ArrayLike<number>) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

describe('bump basis and weights', () => {
  it('the basis is orthonormal (SDK g_localBumpBasis)', () => {
    for (let i = 0; i < 3; i++) {
      expect(dot(BUMP_BASIS[i], BUMP_BASIS[i])).toBeCloseTo(1, 6);
      for (let j = i + 1; j < 3; j++) expect(dot(BUMP_BASIS[i], BUMP_BASIS[j])).toBeCloseTo(0, 6);
    }
  });

  it('weights sum to 1; a flat normal weighs the three equally', () => {
    const w = bumpWeights(0, 0, 1);
    expect(w[0] + w[1] + w[2]).toBeCloseTo(1, 6);
    expect(w[0]).toBeCloseTo(1 / 3, 6);
    expect(w[1]).toBeCloseTo(1 / 3, 6);
  });

  it('a normal along a basis direction weighs that basis most (squared cosine, normalised)', () => {
    for (let i = 0; i < 3; i++) {
      const b = BUMP_BASIS[i];
      const w = bumpWeights(b[0], b[1], b[2]);
      expect(w[i]).toBeGreaterThan(0.99);
    }
    // A normal tilted halfway toward basis 1.
    const t = Math.hypot(BUMP_BASIS[1][0], BUMP_BASIS[1][1], BUMP_BASIS[1][2] + 1);
    const n = [BUMP_BASIS[1][0] / t, BUMP_BASIS[1][1] / t, (BUMP_BASIS[1][2] + 1) / t];
    const w = bumpWeights(n[0], n[1], n[2]);
    expect(w[1]).toBeGreaterThan(w[0]);
    expect(w[1]).toBeGreaterThan(w[2]);
  });

  it('never produces NaN for a normal pointing into the surface', () => {
    const w = bumpWeights(0, 0, -1);
    expect(w.every((x) => Number.isFinite(x))).toBe(true);
  });

  it('OpenGL normals flip Y into texture space', () => {
    expect(openglNormalToTangent(0.2, 0.3, 0.9)).toEqual([0.2, -0.3, 0.9]);
  });
});

describe('tangent frame', () => {
  it('floor with texture S = +X, T = +Y', () => {
    const f = bumpTangentFrame([1, 0, 0], [0, 1, 0], [0, 0, 1]);
    expect(f.s).toEqual([1, 0, 0]);
    expect(f.t[0]).toBeCloseTo(0);
    expect(f.t[1]).toBeCloseTo(1);
  });

  it('keeps T on the texture T side for a mirrored mapping', () => {
    const f = bumpTangentFrame([1, 0, 0], [0, -1, 0], [0, 0, 1]);
    expect(f.t[1]).toBeCloseTo(-1);
    const g = bumpTangentFrame([1, 0, 0], [0, 1, 0], [0, 0, -1]);
    expect(dot(g.t, [0, 1, 0])).toBeGreaterThan(0.99);
  });

  it('is orthonormal and projects S into the plane for sheared vectors', () => {
    const n = [0, 0.6, 0.8];
    const f = bumpTangentFrame([1, 0.3, 0.2], [0.1, 0.9, -0.4], n);
    expect(dot(f.s, f.s)).toBeCloseTo(1, 6);
    expect(dot(f.t, f.t)).toBeCloseTo(1, 6);
    expect(dot(f.s, f.n)).toBeCloseTo(0, 6);
    expect(dot(f.t, f.n)).toBeCloseTo(0, 6);
    expect(dot(f.s, f.t)).toBeCloseTo(0, 6);
  });

  it('survives S along the normal', () => {
    const f = bumpTangentFrame([0, 0, 1], [0, 1, 0], [0, 0, 1]);
    expect(f.s.every(Number.isFinite)).toBe(true);
    expect(dot(f.s, f.n)).toBeCloseTo(0, 6);
  });

  it('basis directions in the world sit 54.7 degrees above the plane', () => {
    const f = bumpTangentFrame([1, 0, 0], [0, 1, 0], [0, 0, 1]);
    for (let i = 0; i < 3; i++) expect(bumpBasisWorld(f, i)[2]).toBeCloseTo(1 / Math.sqrt(3), 6);
  });
});

describe('filmic curve', () => {
  it('is monotonic, black at 0, and compresses highlights below 1', () => {
    expect(filmicCurve(0)).toBe(0);
    let prev = -1;
    for (let x = 0; x <= 8; x += 0.25) {
      const y = filmicCurve(x);
      expect(y).toBeGreaterThanOrEqual(prev);
      expect(y).toBeLessThanOrEqual(1);
      prev = y;
    }
    expect(filmicCurve(0.18)).toBeGreaterThan(0.1);
    expect(filmicCurve(0.18)).toBeLessThan(0.3);
    expect(filmicCurve(4)).toBeGreaterThan(0.95);
  });
});
