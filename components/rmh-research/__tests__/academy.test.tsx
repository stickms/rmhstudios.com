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

const { currentStep, Scene, SceneDots, Step, stepWindow } = await import('../motion/Scene');
const { FieldPlate, usePlateFigures } = await import('../plates');

describe('pinned scenes', () => {
  it('render in flow mode on the server: not armed, every step present and focusable', () => {
    const html = renderToString(
      <Scene len={3} steps={2}>
        <Step index={0} count={2}>
          first
        </Step>
        <Step index={1} count={2}>
          second
        </Step>
        <SceneDots count={2} />
      </Scene>,
    );
    expect(html).not.toContain('is-armed');
    expect(html).not.toContain('inert');
    expect(html).toContain('first');
    expect(html).toContain('second');
    expect(html.match(/data-step="/g)).toHaveLength(2);
  });
  it('tile the pinned span between steps and pick the current one', () => {
    expect(stepWindow(0, 4)).toEqual({ a: 0, b: 25 });
    expect(stepWindow(3, 4)).toEqual({ a: 75, b: 100 });
    expect(currentStep(0, 4)).toBe(0);
    expect(currentStep(0.5, 4)).toBe(2);
    expect(currentStep(1, 4)).toBe(3);
    expect(currentStep(0.7, 1)).toBe(0);
  });
});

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
