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
    select({ location: { pathname: '/rmh-capital/strategy' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: StrategyPage, ALLOCATION } = await import('../StrategyPage');
const { default: HistoryPage, PANEL_YEARS, stretches } = await import('../HistoryPage');

/** The page's body: everything before the end panel (which alone carries the satire notice). */
const body = (s: string) => s.slice(0, s.indexOf('<footer'));
const text = (s: string) => s.replace(/<[^>]+>/g, ' ').replace(/&#x27;|&#39;/g, "'").replace(/&amp;/g, '&');

describe('the strategy page', () => {
  const out = renderToString(createElement(StrategyPage));

  it('names its four parts plainly, one h1', () => {
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    const tx = text(body(out));
    for (const h of ['Strategy', 'Our five theses', 'How the firm’s capital is allocated', 'What we will not do']) {
      expect(tx).toContain(h);
    }
    expect(tx).not.toMatch(/work of (fiction|satire)/i);
  });

  it('holds the five theses as one stack of cards, each with its claim, commitment and what would prove it wrong', () => {
    expect(out.match(/data-rc-stack="/g)?.length).toBe(1);
    expect(out).toContain('data-rc-stack="cards"');
    expect(out.match(/class="rc-stack-item rc-st-card"/g)?.length).toBe(5);
    expect(out.match(/class="rc-st-wrong rc-tone-deep"/g)?.length).toBe(5);
    expect(out.match(/It commits us to/g)?.length).toBe(5);
    // No deep panels of their own any more: the deep half lives inside each card.
    expect(out).not.toMatch(/class="rc-panel[^"]*rc-tone-deep[^"]*rc-st/);
  });

  it('shows the six shares once, as one table with a bar to scale in each row, and links every business', () => {
    const at = out.indexOf('id="capital"');
    const end = out.indexOf('id="limits"');
    const panel = out.slice(at, end);
    expect(panel.match(/<table/g)?.length).toBe(1);
    expect(panel).not.toContain('rc-st-map');
    expect(panel.match(/class="rc-st-bar"/g)?.length).toBe(ALLOCATION.length);
    expect(panel.match(/href="\/rmh-capital\/businesses\//g)?.length).toBe(ALLOCATION.length);
    for (const a of ALLOCATION) expect(text(panel)).toMatch(new RegExp(`${a.pct}[ ]*%`));
    expect(ALLOCATION.reduce((s, a) => s + a.pct, 0)).toBe(100);
  });

  it('opens with one group (name, one sentence) and keeps the theses free of small labels', () => {
    const lead = out.slice(out.indexOf('rc-st-lead'), out.indexOf('id="theses"'));
    expect(lead).toContain('Five beliefs the firm is built on, each with the evidence that would prove it wrong.');
    expect(lead).not.toContain('After them');
    expect(out.match(/<dt class="rc-visually-hidden">/g)?.length).toBe(10);
    expect(out).not.toMatch(/<dt class="rc-t-small">/);
  });
});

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
    expect(out.match(/class="rc-panel rc-panel--auto rc-tone-paper rc-hist-ev"/g)?.length).toBe(6);
    expect(out.match(/<img /g)?.length).toBe(6);
    expect(out).not.toMatch(/<img [^>]*alt=""/);
    expect(out).toMatch(/class="rc-panel rc-break[^"]*" data-rc-panel="" data-x="1620" data-x-end="1933" role="separator" aria-label="313 years"/);
    expect(out.match(/role="separator"/g)?.length).toBe(4);
    expect(out).not.toContain('<figcaption');
  });

  it('keeps the firm’s own years in one stack, with what to read next in its last entry', () => {
    expect(out.match(/data-rc-stack="column"/g)?.length).toBe(1);
    // Two items of one year each, then the last two years sharing one so the column ends on an item that heads the window.
    expect(out.match(/class="rc-stack-item rc-hist-own"/g)?.length).toBe(2);
    expect(out.match(/class="rc-stack-item rc-hist-pair"/g)?.length).toBe(1);
    expect(out.match(/class="rc-hist-own"/g)?.length).toBe(2);
    const last = body(out).slice(out.indexOf('id="y2026"'));
    expect(last).toContain('The integrated platform');
    expect(last).toContain('href="/rmh-capital/strategy"');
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
