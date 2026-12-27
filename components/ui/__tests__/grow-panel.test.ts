/** The account menu's shape (`components/ui/grow-panel.ts`): the trigger's circle at one end, the panel at the other. */
import { describe, expect, it } from 'vitest';
import { carried, grownAt, outline, settle } from '../grow-panel';

const CIRCLE = { w: 0, h: 0 };
const PANEL = { w: 1, h: 1 };

describe('grow-panel', () => {
  it("is the trigger's circle when closed and the panel when open", () => {
    expect(outline(CIRCLE, 44, 20, 'right')).toEqual({
      inset: '0 0 calc(100.000% - 44.000px) calc(100.000% - 44.000px)',
      round: '22.00px',
    });
    const open = outline(PANEL, 44, 20, 'right');
    expect(open.inset).toBe('0 0 calc(0.000% - 0.000px) calc(0.000% - 0.000px)');
    expect(Number.parseFloat(open.round)).toBeCloseTo(20);
  });

  it('grows away from the corner the trigger stands in', () => {
    expect(outline(CIRCLE, 44, 20, 'left').inset).toBe('0 calc(100.000% - 44.000px) calc(100.000% - 44.000px) 0');
  });

  it('only ever grows on the way open, the width ahead of the height, and lands without a bounce', () => {
    let last = CIRCLE;
    for (let t = 0.05; t < 1; t += 0.05) {
      const now = grownAt(CIRCLE, PANEL, t);
      expect(now.w).toBeGreaterThan(last.w);
      expect(now.h).toBeGreaterThan(last.h);
      expect(now.w).toBeGreaterThan(now.h);
      expect(now.w).toBeLessThanOrEqual(1);
      last = now;
    }
    expect(settle(0, 10)).toBe(0);
    expect(settle(1, 10)).toBe(1);
  });

  it('turns round from the size it is, not from an end', () => {
    const half = grownAt(CIRCLE, PANEL, 0.2);
    expect(grownAt(half, CIRCLE, 0)).toEqual(half);
  });

  it("keeps a row's text at the moving edge", () => {
    expect(carried(0, 44, 248)).toBe(204);
    expect(carried(1, 44, 248)).toBe(0);
  });
});
