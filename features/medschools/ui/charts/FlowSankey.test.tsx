import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { FlowSankey, flowLayout } from './FlowSankey';

const edges = [
  { slug: 'yale', name: 'Yale School of Medicine', people: 8, pct: 67 },
  { slug: 'duke', name: 'Duke', people: 4, pct: 33 },
];

describe('flowLayout', () => {
  it('sizes each band by its people and keeps the right-hand nodes apart', () => {
    const l = flowLayout(edges, 200);
    expect(l[0]!.h / l[1]!.h).toBeCloseTo(2);
    expect(l[0]!.leftY + l[0]!.h).toBeCloseTo(l[1]!.leftY);
    expect(l[1]!.rightY).toBeGreaterThan(l[0]!.rightY + l[0]!.h);
    expect(l.every((b) => b.h > 0 && b.rightY >= 0 && b.rightY + b.h <= 200)).toBe(true);
  });

  it('is empty for no edges', () => {
    expect(flowLayout([], 200)).toEqual([]);
  });
});

describe('FlowSankey', () => {
  const html = renderToString(
    <FlowSankey edges={edges} label="Where members also interviewed" pctText={(n) => `${n}%`} />,
  );

  it('draws one band per edge, names each school with its share, and is one labelled image', () => {
    expect(html.match(/<path/g)).toHaveLength(2);
    expect(html).toContain('Yale School of Medicine');
    expect(html).toContain('67%');
    expect(html).toContain('role="img"');
    expect(html).toContain('aria-label="Where members also interviewed"');
  });

  it('colours bands with chart tokens only, never a hex', () => {
    expect(html).toContain('var(--app-med-chart-1)');
    expect(html).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
  });

  it('draws nothing for no edges', () => {
    expect(renderToString(<FlowSankey edges={[]} label="x" pctText={(n) => `${n}%`} />)).toBe('');
  });
});
