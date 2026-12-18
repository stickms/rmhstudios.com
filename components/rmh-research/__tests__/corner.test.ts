// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { CORNER_START, cornerStep, type CornerState } from '../paper/corner';

const run = (ys: number[], from: CornerState = CORNER_START) => ys.reduce(cornerStep, from);

describe('the folded corner', () => {
  it('stays near the top of the page', () => {
    expect(run([20, 60, 120]).away).toBe(false);
  });
  it('steps aside after a downward move past 160px', () => {
    expect(run([100, 200, 240]).away).toBe(true);
  });
  it('returns on a small upward move', () => {
    expect(run([100, 200, 240, 236]).away).toBe(true);
    expect(run([100, 200, 240, 230, 228]).away).toBe(false);
  });
  it('returns at the top of the page', () => {
    expect(run([300, 400, 10, 0]).away).toBe(false);
  });
  it('ignores an event that moved nowhere', () => {
    const s = run([300, 400]);
    expect(cornerStep(s, 400)).toBe(s);
  });
});
