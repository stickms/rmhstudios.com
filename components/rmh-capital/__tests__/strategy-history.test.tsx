// @vitest-environment node
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) => {
      let out = o?.defaultValue ?? _k;
      for (const [k, v] of Object.entries(o ?? {})) out = out.replaceAll(`{{${k}}}`, String(v));
      return out;
    },
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    ({ to, children, ...rest }: { to: string; children?: ReactNode; [k: string]: unknown }) => {
      const { hash: _h, search: _s, params: _p, viewTransition: _v, activeProps: _a, ...attrs } = rest;
      return createElement(Comp, { ...attrs, href: to }, children);
    },
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-capital/platform' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: HistoryPage, PANEL_YEARS, stretches } = await import('../HistoryPage');

/** The page's body: everything before the end panel (which alone carries the satire notice). */
const body = (s: string) => s.slice(0, s.indexOf('<footer'));
const text = (s: string) => s.replace(/<[^>]+>/g, ' ').replace(/&#x27;|&#39;/g, "'").replace(/&amp;/g, '&');

describe('the history page', () => {
  const out = renderToString(createElement(HistoryPage));

  it('breaks every gap longer than a panel and keeps the short ones to scale', () => {
    const lay = stretches([1397, 1494, 1609, 1933, 1999, 2010], 2023);
    expect(lay.map((s) => s.gap?.years ?? 0)).toEqual([86, 104, 313, 55, 0, 0]);
    expect(lay[4]!.shown).toBe(2010);
    expect(lay[5]!.shown).toBe(2023);
    for (const [i, s] of lay.entries()) {
      if (s.gap) expect(s.gap.from).toBe([1397, 1494, 1609, 1933][i]! + PANEL_YEARS);
    }
  });

  it('renders six events with their pictures and four labelled breaks whose readout spans the skipped years', () => {
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    expect(out.match(/class="rc-panel rc-panel--auto rc-tone-paper rc-hist-ev( rc-hist-ev--first)?"/g)?.length).toBe(6);
    expect(out.match(/<img /g)?.length).toBe(6);
    expect(out).not.toMatch(/<img [^>]*alt=""/);
    expect(out).toMatch(/class="rc-panel rc-break[^"]*" data-rc-panel="" data-x="1620" data-x-end="1933" role="separator" aria-label="313 years"/);
    expect(out.match(/role="separator"/g)?.length).toBe(4);
    expect(out).not.toContain('<figcaption');
  });

  it('keeps the firm’s own years in one stack, with what to read next in its last entry', () => {
    expect(out.match(/data-rc-stack="column"/g)?.length).toBe(1);
    // One item per year; the tape reads the last ones together at one stop, so none is merged into another.
    expect(out.match(/class="rc-stack-item rc-hist-own"/g)?.length).toBe(4);
    expect(out.match(/class="rc-stack-item rc-hist-pair"/g)?.length ?? 0).toBe(0);
    const last = body(out).slice(out.indexOf('id="y2026"'));
    expect(last).toContain('href="/rmh-capital/platform"');
    expect(last.match(/<a /g)?.length ?? 0).toBe(1);
    expect(text(last)).toContain('Nine new offices open, from Los Angeles to Tokyo.');
    const tx = text(body(out));
    expect(tx).toContain('Our four years');
    expect(tx).not.toContain('written down');
    expect(tx).not.toMatch(/work of (fiction|satire)|is fiction/i);
  });

  it('names each date by its place and what happened there, and builds the firm’s mark in the stack’s aside', () => {
    const tx = text(body(out));
    for (const h of [
      'Florence: the Medici bank',
      'Venice: double-entry bookkeeping',
      'Amsterdam: the Wisselbank',
      'Washington: the Banking Act of 1933',
      'The Gramm–Leach–Bliley Act',
      'Basel III and the Volcker Rule',
    ]) {
      expect(tx).toContain(h);
    }
    const mark = out.slice(out.indexOf('class="rc-hist-mark"'), out.indexOf('</svg>', out.indexOf('class="rc-hist-mark"')));
    expect(mark).toContain('aria-hidden="true"');
    // Six sides, six spokes, six corners and the centre; a step for each of the four years.
    expect(mark.match(/class="rc-hist-mk-line/g)?.length).toBe(12);
    expect(mark.match(/class="rc-hist-mk-node/g)?.length).toBe(7);
    for (const k of [0, 1, 2, 3]) expect(mark).toContain(`rc-hist-mk-s${k}`);
  });
});
