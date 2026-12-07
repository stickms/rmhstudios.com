// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { distanceToBox, magneticOffset } from '../motion/magnetic-math';

vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn(), quickTo: vi.fn(), to: vi.fn(), set: vi.fn() }, ScrollTrigger: {} }));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, ref: _ref, to: _to, ...rest }: Record<string, unknown>) => createElement('a', rest, children as never),
  useRouterState: () => '/',
}));

const box = { left: 100, top: 100, width: 100, height: 40 };

describe('magneticOffset', () => {
  it('is null beyond 90px', () => {
    expect(magneticOffset(box, 400, 120)).toBeNull();
    expect(distanceToBox(box, 150, 120)).toBe(0);
  });
  it('is zero at the centre', () => {
    expect(magneticOffset(box, 150, 120)).toEqual({ x: 0, y: 0 });
  });
  it('leans toward the pointer and never exceeds 10 / 8', () => {
    const o = magneticOffset(box, 260, 120)!;
    expect(o.x).toBeGreaterThan(0);
    expect(o.x).toBeLessThanOrEqual(10);
    const far = magneticOffset(box, 100, 40)!;
    expect(far.y).toBeLessThan(0);
    expect(far.y).toBeGreaterThanOrEqual(-8);
  });
});

describe('Cta', () => {
  it('server-renders the label in a span, unhidden', async () => {
    const { Cta } = await import('../shared');
    const props = { to: '/rmh-pmc/contact' as const, children: 'Request a briefing' };
    const html = renderToString(createElement(Cta, props));
    expect(html).toContain('<span class="cta-label">Request a briefing</span>');
    expect(html).not.toContain('style=');
  });
});
