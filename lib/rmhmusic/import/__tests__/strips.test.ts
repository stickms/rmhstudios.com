import { describe, expect, it } from 'vitest';
import { cutStrips } from '../strips';

const W = 1000;
/** A page: `systems` bands of ink (height 60) separated by blank gaps (height `gap`), with blank margins. */
function page(systems: number, gap = 40, margin = 50): number[] {
  const rows: number[] = new Array<number>(margin).fill(0);
  for (let s = 0; s < systems; s++) {
    rows.push(...new Array<number>(60).fill(500));
    if (s < systems - 1) rows.push(...new Array<number>(gap).fill(0));
  }
  rows.push(...new Array<number>(margin).fill(0));
  return rows;
}

describe('cutStrips', () => {
  it('sends a short page whole, margins trimmed', () => {
    expect(cutStrips(page(1), W)).toEqual([{ y0: 50, y1: 110 }]);
  });

  it('cuts in the blank gaps between systems, never through ink', () => {
    const rows = page(8);
    const strips = cutStrips(rows, W);
    expect(strips.length).toBeGreaterThan(1);
    for (const s of strips.slice(0, -1)) expect(rows[s.y1]).toBe(0);
    // Covers the content with no overlap and no hole.
    for (let i = 1; i < strips.length; i++) expect(strips[i]!.y0).toBe(strips[i - 1]!.y1);
    expect(strips[0]!.y0).toBe(50);
    expect(strips.at(-1)!.y1).toBe(rows.length - 50);
  });

  it('never returns more than the cap, even for a long page', () => {
    expect(cutStrips(page(60, 10), W).length).toBeLessThanOrEqual(8);
    expect(cutStrips(page(60, 10), W, { max: 3 }).length).toBeLessThanOrEqual(3);
  });

  it('cuts a page with no gaps evenly, and a blank page whole', () => {
    expect(cutStrips(new Array<number>(1000).fill(900), W).length).toBeGreaterThan(1);
    expect(cutStrips(new Array<number>(200).fill(0), W)).toEqual([{ y0: 0, y1: 200 }]);
    expect(cutStrips([], W)).toEqual([]);
  });
});
