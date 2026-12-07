import { describe, expect, it } from 'vitest';
import { growArbor } from '../arbor';

const TIPS = [
  [560, 60],
  [560, 164],
  [560, 268],
  [560, 372],
  [560, 476],
  [560, 580],
] as const;

describe('the dendritic arbor', () => {
  const a = growArbor(88, { x: 110, y: 320, r: 34 }, TIPS);
  it('is the same drawing for the same seed, and another for another seed', () => {
    expect(growArbor(88, { x: 110, y: 320, r: 34 }, TIPS)).toEqual(a);
    expect(growArbor(89, { x: 110, y: 320, r: 34 }, TIPS).paths[0]!.d).not.toBe(a.paths[0]!.d);
  });
  it('reaches every tip it was given, in order, with a branch ending exactly there', () => {
    expect(a.tips).toEqual(TIPS.map((t) => [t[0], t[1]]));
    for (const [x, y] of TIPS) {
      expect(a.paths.some((p) => !p.twig && p.d.endsWith(`${x} ${y}`))).toBe(true);
    }
  });
  it('tapers: deeper branches are thinner, and every path has finite coordinates', () => {
    const edges = a.paths.filter((p) => !p.twig);
    const trunk = edges.find((p) => p.depth === 0)!;
    const deepest = edges.reduce((m, p) => (p.depth > m.depth ? p : m));
    expect(trunk.w).toBeGreaterThan(deepest.w);
    for (const p of a.paths) expect(p.d).not.toMatch(/NaN|Infinity/);
    expect(a.soma).toMatch(/^M.*Z$/);
  });
});
