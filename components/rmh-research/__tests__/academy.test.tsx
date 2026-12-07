// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { FIELDS } from '@/lib/rmh-research/fields';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k,
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, className }: { to: string; params?: Record<string, string>; children?: unknown; className?: string }) =>
    createElement('a', { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? ''), className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-research' } }),
  getRouteApi: () => ({ useParams: () => ({}) }),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { FieldPlate, usePlateFigures } = await import('../plates');

describe('the cabinet of plates', () => {
  function Figures() {
    const figs = usePlateFigures();
    return createElement('ol', null, ...FIELDS.map((f) => createElement('li', { key: f.id, 'data-n': figs(f.id).length })));
  }
  it('engraves a plate for every field', () => {
    for (const f of FIELDS) {
      const svg = renderToString(createElement(FieldPlate, { field: f.id }));
      expect(svg, f.id).toMatch(/^<svg/);
      expect((svg.match(/<(path|circle|ellipse|line|polyline|polygon)\b/g) ?? []).length, f.id).toBeGreaterThanOrEqual(5);
    }
  });
  it('describes at least two figures on every plate', () => {
    const html = renderToString(createElement(Figures));
    const counts = [...html.matchAll(/data-n="(\d+)"/g)].map((m) => Number(m[1]));
    expect(counts).toHaveLength(FIELDS.length);
    for (const n of counts) expect(n).toBeGreaterThanOrEqual(2);
  });
});
