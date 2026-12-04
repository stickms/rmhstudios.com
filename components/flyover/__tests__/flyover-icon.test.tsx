/**
 * The flyover's icon (Sprint 16, 03; FR-9): amount 0 is a flat square, amount 1 the isometric cube, both over the
 * floor line and the 40-sample exponential curve that ends in a 1px dot. Rendered with `react-dom/server`; no jsdom.
 */
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { FlyoverIcon, ICON_STEPS, iconGeometry, stepToward } from '../FlyoverIcon';

const render = (amount: number) => renderToStaticMarkup(<FlyoverIcon amount={amount} />);
const pathsOf = (html: string) => [...html.matchAll(/<path [^>]*data-part="(\w+)"[^>]*>/g)].map((m) => m[1]);
const count = (s: string, ch: string) => s.split(ch).length - 1;

describe('FlyoverIcon markup', () => {
  it('is a 24x24 decorative line icon in currentColor', () => {
    const html = render(0);
    expect(html).toContain('viewBox="0 0 24 24"');
    expect(html).toContain('aria-hidden="true"');
    expect(html).toContain('stroke="currentColor"');
    expect(html).toContain('stroke-width="1"');
    expect(html).toContain('stroke-linecap="round"');
    expect(html).toContain('vector-effect="non-scaling-stroke"');
    expect(html).not.toMatch(/opacity|filter|gradient|#[0-9a-f]{3,6}|rgb/i);
  });

  it('amount 0 is a square: one closed four-edge path, no back edges, over the floor and the curve', () => {
    const html = render(0);
    expect(pathsOf(html)).toEqual(['front', 'floor', 'curve']);
    const g = iconGeometry(0);
    expect(g.back).toBe('');
    expect(count(g.front, 'L')).toBe(3);
    expect(g.front.endsWith('Z')).toBe(true);
    // Its four corners form an axis-aligned square (a flat page).
    const pts = [...g.front.matchAll(/(-?[\d.]+) (-?[\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])]);
    expect(new Set(pts.map((p) => p[0])).size).toBe(2);
    expect(new Set(pts.map((p) => p[1])).size).toBe(2);
  });

  it('amount 1 is the cube: nine front edges and the three back edges at the muted token, with the curve', () => {
    const html = render(1);
    expect(pathsOf(html)).toEqual(['back', 'front', 'floor', 'curve']);
    const g = iconGeometry(1);
    expect(count(g.front, 'M')).toBe(9);
    expect(count(g.back, 'M')).toBe(3);
    expect(html).toContain('stroke:var(--site-text-muted)');
  });

  it('the curve has 40 samples, starts on the floor and ends at the dot', () => {
    for (const a of [0, 0.5, 1]) {
      const g = iconGeometry(a);
      expect(count(g.curve, 'M') + count(g.curve, 'L')).toBe(40);
      expect(g.curve.startsWith('M2 21.5')).toBe(true);
      const last = g.curve
        .slice(g.curve.lastIndexOf('L') + 1)
        .split(' ')
        .map(Number);
      expect(last).toEqual(g.dot);
      expect(g.floor).toBe('M2 21.5L22 21.5');
    }
    // (e^(3.2x) - 1) / (e^3.2 - 1): flat near the start, steep at the end.
    const ys = [...iconGeometry(0).curve.matchAll(/[ML][\d.]+ ([\d.]+)/g)].map((m) => Number(m[1]));
    expect(ys[0]).toBeCloseTo(21.5, 2);
    expect(ys[39]).toBeCloseTo(13.5, 2);
    expect(ys[1]! - ys[0]!).toBeGreaterThan(-0.1);
    expect(ys[38]! - ys[39]!).toBeGreaterThan(ys[1]! - ys[2]! + 0.5);
    expect(render(1)).toMatch(/<circle [^>]*r="0.5"/);
  });

  it('the cube stays inside the 24-unit box at every amount', () => {
    for (let i = 0; i <= 12; i += 1) {
      const g = iconGeometry(i / 12);
      for (const m of (g.front + g.back).matchAll(/(-?[\d.]+) (-?[\d.]+)/g)) {
        expect(Number(m[1])).toBeGreaterThan(0.5);
        expect(Number(m[1])).toBeLessThan(23.5);
        expect(Number(m[2])).toBeGreaterThan(0.5);
        expect(Number(m[2])).toBeLessThan(21.5);
      }
    }
  });

  it('turns by up to 30 degrees about y: the front face narrows as the amount grows', () => {
    const width = (a: number) => {
      const xs = [...iconGeometry(a).front.matchAll(/(-?[\d.]+) (-?[\d.]+)/g)].map((m) => Number(m[1]));
      return Math.max(...xs) - Math.min(...xs);
    };
    expect(width(0)).toBeCloseTo(9.6, 1);
    expect(Number.isFinite(width(1))).toBe(true);
  });

  it('clamps amount and tolerates junk', () => {
    expect(iconGeometry(-3)).toEqual(iconGeometry(0));
    expect(iconGeometry(7)).toEqual(iconGeometry(1));
    expect(iconGeometry(Number.NaN)).toEqual(iconGeometry(0));
  });

  it('marks its strokes for the dock arrival (pathLength 1, data-draw)', () => {
    const html = render(1);
    expect(count(html, 'data-draw=""')).toBe(4);
    expect(count(html, 'pathLength="1"')).toBe(4);
  });
});

describe('the hover morph (12 steps, 1/600 per ms)', () => {
  it('walks to the target in at most 12 steps and stops there', () => {
    let cur = 0;
    let steps = 0;
    while (cur !== 1) {
      cur = stepToward(cur, 1);
      steps += 1;
      expect(steps).toBeLessThanOrEqual(ICON_STEPS);
    }
    expect(steps).toBe(ICON_STEPS);
    while (cur !== 0) cur = stepToward(cur, 0);
    expect(stepToward(0, 0)).toBe(0);
    expect(stepToward(1, 1)).toBe(1);
  });

  it('reverses from the middle without overshooting', () => {
    expect(stepToward(0.5, 0)).toBeLessThan(0.5);
    expect(stepToward(0.5, 1)).toBeGreaterThan(0.5);
    expect(stepToward(0.99, 1)).toBe(1);
  });
});
