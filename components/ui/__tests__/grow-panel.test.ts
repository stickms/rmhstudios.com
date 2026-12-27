/** The account menu's shape (`components/ui/grow-panel.ts`): the trigger's circle at one end, the panel at the other. */
import { describe, expect, it } from 'vitest';
import { grownAt, outline, settle } from '../grow-panel';

const CIRCLE = { w: 0, h: 0 };
const PANEL = { w: 1, h: 1 };
const AT = { d: 44, radius: 20, corner: 'right', pad: 8 } as const;

describe('grow-panel', () => {
  it("is the trigger's circle when closed and the panel when open", () => {
    expect(outline(CIRCLE, AT)).toEqual({
      inset: '8.000px 8.000px calc(100.000% - 52.000px) calc(100.000% - 52.000px)',
      round: '22.00px',
    });
    const open = outline(PANEL, AT);
    expect(open.inset).toBe('0.000px 0.000px calc(0.000% - 0.000px) calc(0.000% - 0.000px)');
    expect(Number.parseFloat(open.round)).toBeCloseTo(20);
  });

  it('grows away from the corner the trigger stands in', () => {
    expect(outline(CIRCLE, { ...AT, corner: 'left' }).inset).toBe(
      '8.000px calc(100.000% - 52.000px) calc(100.000% - 52.000px) 8.000px',
    );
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

  it('rolls up before it draws in on the way back, so the rows are gone before the edge reaches them', () => {
    expect(grownAt(PANEL, CIRCLE, 0.2).w).toBe(1);
    expect(grownAt(PANEL, CIRCLE, 0.2).h).toBeLessThan(0.5);
    expect(grownAt(PANEL, CIRCLE, 1)).toEqual(CIRCLE);
  });
});
