import { describe, expect, it } from 'vitest';
import { COHORT_K, COHORT_MIN, nearest, score, type Candidate, type Viewer } from './similarity';

const SECRET = 'cohort-secret-0123456789abcdef';
const days = (o: Record<string, number>) => new Map(Object.entries(o));
const viewer = (over: Partial<Viewer> = {}): Viewer => ({
  program: 'REG',
  schools: new Set(['a', 'b', 'c']),
  interviewDays: days({ a: 100, b: 120 }),
  gpa: 3.8,
  mcat: 515,
  ...over,
});
const cand = (personHash: string, over: Partial<Candidate> = {}): Candidate => ({
  personHash,
  program: 'REG',
  interviewDays: days({ a: 100 }),
  gpa: null,
  mcat: null,
  ...over,
});

describe('score', () => {
  it('more shared interview schools score higher', () => {
    const v = viewer();
    expect(score(v, cand('x', { interviewDays: days({ a: 100, b: 120 }) }))).toBeGreaterThan(
      score(v, cand('y', { interviewDays: days({ a: 100 }) })),
    );
  });

  it('the same program beats a different one, an unknown one sits between', () => {
    const v = viewer();
    const same = score(v, cand('x'));
    const unknown = score(v, cand('x', { program: null }));
    const other = score(v, cand('x', { program: 'PHD' }));
    expect(same).toBeGreaterThan(unknown);
    expect(unknown).toBeGreaterThan(other);
  });

  it('closer interview timing on a shared school scores higher, and far apart adds nothing', () => {
    const v = viewer();
    const near = score(v, cand('x', { interviewDays: days({ a: 102 }) }));
    const far = score(v, cand('x', { interviewDays: days({ a: 190 }) }));
    expect(near).toBeGreaterThan(far);
  });

  it('closer stats score higher; a missing stat neither helps nor hurts', () => {
    const v = viewer();
    const close = score(v, cand('x', { gpa: 3.8, mcat: 515 }));
    const distant = score(v, cand('x', { gpa: 3.0, mcat: 495 }));
    const none = score(v, cand('x'));
    expect(close).toBeGreaterThan(distant);
    expect(none).toBeLessThanOrEqual(close);
    expect(score(v, cand('x', { gpa: null, mcat: null }))).toBe(none);
  });

  it('is within 0 to 1 and zero with nothing in common', () => {
    const v = viewer({ program: null, gpa: null, mcat: null });
    expect(score(v, cand('x', { program: null, interviewDays: days({ z: 10 }) }))).toBeGreaterThanOrEqual(0);
    expect(score(v, cand('x'))).toBeLessThanOrEqual(1);
    expect(
      score(
        viewer({ schools: new Set(), interviewDays: days({}) }),
        cand('x', { program: 'PHD', interviewDays: days({ z: 1 }) }),
      ),
    ).toBe(0);
  });
});

describe('nearest', () => {
  const many = (n: number) =>
    Array.from({ length: n }, (_, i) => cand(`p${i}`, { interviewDays: days({ a: 100 + (i % 20) }) }));

  it('constants: 30 chosen, at least 5 candidates', () => {
    expect(COHORT_K).toBe(30);
    expect(COHORT_MIN).toBe(5);
  });

  it('returns exactly K members from many candidates', () => {
    expect(nearest(viewer(), many(80), SECRET)).toHaveLength(30);
  });

  it('returns fewer than K when fewer qualify, but null under the minimum', () => {
    expect(nearest(viewer(), many(12), SECRET)).toHaveLength(12);
    expect(nearest(viewer(), many(4), SECRET)).toBeNull();
  });

  it('ignores candidates with no positive score', () => {
    const none = Array.from({ length: 10 }, (_, i) => cand(`z${i}`, { program: 'PHD', interviewDays: days({ q: 1 }) }));
    expect(nearest(viewer({ schools: new Set(['a']), interviewDays: days({ a: 1 }) }), none, SECRET)).toBeNull();
  });

  it('is stable: the same group in any input order, ties broken by a keyed hash', () => {
    const cs = many(60);
    const a = nearest(viewer(), cs, SECRET)!.map((c) => c.personHash);
    const b = nearest(viewer(), [...cs].reverse(), SECRET)!.map((c) => c.personHash);
    expect(b).toEqual(a);
    const other = nearest(viewer(), cs, 'other-secret-0123456789abcdef')!.map((c) => c.personHash);
    expect(new Set(other).size).toBe(30);
  });

  it('still orders stably when no person secret is configured', () => {
    const cs = many(60);
    const a = nearest(viewer(), cs, '')!.map((c) => c.personHash);
    expect(nearest(viewer(), [...cs].reverse(), '')!.map((c) => c.personHash)).toEqual(a);
    expect(a).toHaveLength(30);
  });

  it('returns the original candidate objects and nothing extra', () => {
    const cs = many(10);
    for (const c of nearest(viewer(), cs, SECRET)!) expect(cs).toContain(c);
  });
});
