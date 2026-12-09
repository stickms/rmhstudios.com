import { describe, expect, it } from 'vitest';
import { buildScene, SCOPE_POINTS, type ModuleId, type Params } from '../math/scene';

const PARAMS: Params = {
  itr: { n: 4, p: 0.9, secs: 1 },
  nyq: { fs: 1000, f: 300 },
  noise: { r: 1e6, temp: 300, bw: 10_000 },
  chance: { n: 40, k: 12 },
  dec: { units: 32 },
};

describe('the instrument scene builder', () => {
  const ids = Object.keys(PARAMS) as ModuleId[];

  it.each(ids)('%s gives a trace of SCOPE_POINTS values in 0..1', (id) => {
    const s = buildScene(id, PARAMS);
    expect(s.id).toBe(id);
    expect(s.main).toHaveLength(SCOPE_POINTS);
    for (const v of s.main) {
      expect(Number.isFinite(v)).toBe(true);
      expect(v).toBeGreaterThanOrEqual(0);
      expect(v).toBeLessThanOrEqual(1);
    }
    if (s.ref) expect(s.ref).toHaveLength(SCOPE_POINTS);
    for (const c of s.cursors) expect(c.at).toBeGreaterThanOrEqual(0);
  });

  it('is pure: the same parameters give the same trace', () => {
    expect(Array.from(buildScene('noise', PARAMS).main)).toEqual(Array.from(buildScene('noise', PARAMS).main));
  });
});
