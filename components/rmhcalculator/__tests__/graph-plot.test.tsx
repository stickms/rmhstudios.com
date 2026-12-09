import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { GraphPlot } from '../GraphPlot';
import { GRAPH_SERIES_DASH, type GraphPoint, type GraphResult } from '@/lib/rmhcalculator/types';

/**
 * Spec 5.4 and 6.6: a series is drawn through a mask, and only the mask's copy of a run carries `pathLength="1"`. A
 * `pathLength` on the visible path would scale its dash pattern to the whole path and draw series 2 to 4 solid.
 */
const xs = Array.from({ length: 41 }, (_, i) => -2 + i / 10);
const series = (f: (x: number) => number | null): GraphPoint[] => xs.map((x) => [x, f(x)]);
const graph: GraphResult = {
  view: { xMin: -2, xMax: 2, yMin: -4, yMax: 4 },
  xTicks: [-2, -1, 0, 1, 2],
  yTicks: [-4, -2, 0, 2, 4],
  series: [
    { expression: 'x^2 - 3', points: series((x) => x * x - 3) },
    // 1/x: the model marks x = 0 as a break, so this series is two runs.
    { expression: '1/x', points: series((x) => (Math.abs(x) < 1e-9 ? null : 1 / x)) },
    { expression: 'sin(x)', points: series((x) => Math.sin(x)) },
    { expression: 'x^3 - 2x', points: series((x) => x ** 3 - 2 * x) },
  ],
};

const html = renderToStaticMarkup(<GraphPlot graph={graph} />);
const masks = html.match(/<mask\b[\s\S]*?<\/mask>/g) ?? [];
const outside = masks.reduce((rest, m) => rest.replace(m, ''), html);
const visible = outside.match(/<path\b[^>]*class="rmhcalc-plot__line"[^>]*>/g) ?? [];
const attr = (tag: string, name: string) => tag.match(new RegExp(`\\s${name}="([^"]*)"`))?.[1];

describe('GraphPlot: the pen draws through a mask and the dashes stay', () => {
  it('draws one visible path per run, the break included', () => {
    // Three single-run series and the two runs of 1/x.
    expect(visible).toHaveLength(5);
  });

  it('puts no pathLength on any path outside the masks', () => {
    expect(outside).not.toMatch(/<path\b[^>]*pathLength/);
    for (const path of visible) expect(attr(path, 'pathLength')).toBeUndefined();
  });

  it('keeps every series its dash pattern, series 2 to 4 dashed', () => {
    const groups = outside.match(/<g\b[^>]*class="rmhcalc-plot__series"[\s\S]*?<\/g>/g) ?? [];
    expect(groups).toHaveLength(4);
    groups.forEach((group, si) => {
      const paths = group.match(/<path\b[^>]*>/g) ?? [];
      expect(paths.length).toBeGreaterThan(0);
      for (const path of paths) expect(attr(path, 'stroke-dasharray')).toBe(GRAPH_SERIES_DASH[si]);
      // A dashed series is marked so its ends are cut square; the solid one keeps round caps.
      expect(/data-dashed=""/.test(group.match(/<g\b[^>]*>/)?.[0] ?? '')).toBe(si > 0);
    });
    expect(GRAPH_SERIES_DASH.slice(1)).toEqual(['8 5', '2 4', '10 4 2 4']);
  });

  it('gives only the mask copies pathLength="1", one per run', () => {
    expect(masks).toHaveLength(4);
    const copies = masks.flatMap((m) => m.match(/<path\b[^>]*>/g) ?? []);
    expect(copies).toHaveLength(visible.length);
    for (const copy of copies) {
      expect(attr(copy, 'pathLength')).toBe('1');
      expect(attr(copy, 'class')).toBe('rmhcalc-plot__ink');
    }
    // Each copy traces its own run exactly.
    const runs = visible.map((p) => attr(p, 'd'));
    expect(copies.map((c) => attr(c, 'd'))).toEqual(runs);
  });

  it('is a named, focusable graph whose drawing is hidden and left to right', () => {
    expect(html).toContain('role="application"');
    expect(html).toContain('aria-roledescription="graph"');
    expect(html).toMatch(/role="application"[^>]*aria-label="Graph of [^"]*"[^>]*tabindex="0"/);
    expect(html).toMatch(/<svg[^>]*class="rmhcalc-plot__svg"[^>]*direction="ltr"[^>]*aria-hidden="true"/);
    // Tick labels use the true minus sign, so a right-to-left page never turns `-2` into `2-`.
    expect(html).toContain('>−2<');
    expect(html).not.toMatch(/>-\d/);
    // The legend runs 1 to 4 left to right whatever the page's direction.
    expect(html).toMatch(/<figcaption class="rmhcalc-plot__legend" dir="ltr">/);
  });
});
