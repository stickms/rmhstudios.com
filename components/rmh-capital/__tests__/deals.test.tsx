// @vitest-environment node
/**
 * The Deals chapter (journey/DealsChapter.tsx and journey/deals/): the ratio sentence's maths, where the axis puts an
 * amount now that its empty decades are one break, the compare state, and what the chapter's server HTML holds.
 */
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { DEAL_AMOUNT_USD } from '../content/amounts';
import { AXIS_DECADES, BREAK_FROM, BREAK_TO, BREAK_WIDTH, axisFraction, axisUnits } from '../journey/deals/axis';
import { nextPicks } from '../journey/deals/compare';
import { ratioOf, ratioWords } from '../journey/deals/ratio';

const t = (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) => {
  let out = o?.defaultValue ?? _k;
  for (const [k, v] of Object.entries(o ?? {})) out = out.replaceAll(`{{${k}}}`, String(v));
  return out;
};

vi.mock('react-i18next', () => ({ useTranslation: () => ({ t, i18n: { language: 'en' } }) }));

interface MockLinkProps {
  to: string;
  params?: Record<string, string>;
  children?: ReactNode;
  [attr: string]: unknown;
}
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    ({ to, params, search: _s, hash: _h, viewTransition: _vt, activeProps: _ap, ...rest }: MockLinkProps) =>
      createElement(Comp, { ...rest, href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-capital' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

describe('the ratio of two amounts', () => {
  it('is the larger over the smaller, whichever order they come in', () => {
    expect(ratioOf(955e9, 50)).toEqual({ larger: 1, ratio: 1.91e10 });
    expect(ratioOf(50, 955e9)).toEqual({ larger: -1, ratio: 1.91e10 });
    expect(ratioOf(225e6, 35e6).ratio).toBeCloseTo(6.43, 2);
  });

  it('calls two close amounts the same size, and refuses an amount that is not above zero', () => {
    expect(ratioOf(100, 103).larger).toBe(0);
    expect(() => ratioOf(0, 5)).toThrow(RangeError);
    expect(() => ratioOf(5, Number.NaN)).toThrow(RangeError);
  });

  it('says the ratio in words: a decimal under ten, whole numbers above, then the unit', () => {
    expect(ratioWords(t, 1.91e10, 'en')).toBe('19 billion');
    expect(ratioWords(t, 6.43, 'en')).toBe('6.4');
    expect(ratioWords(t, 4.2e3, 'en')).toBe('4.2 thousand');
    expect(ratioWords(t, 2.7e12, 'en')).toBe('2.7 trillion');
  });

  it('reads the four real pairs', () => {
    const r = (a: keyof typeof DEAL_AMOUNT_USD, b: keyof typeof DEAL_AMOUNT_USD) =>
      ratioWords(t, ratioOf(DEAL_AMOUNT_USD[a], DEAL_AMOUNT_USD[b]).ratio, 'en');
    expect(r('nvidiamd', 'rmh-studios')).toBe('19 billion');
    expect(r('nvidiamd', 'university-of-minnesota')).toBe('4.2 thousand');
    expect(r('university-of-minnesota', 'tibetan-buddhism')).toBe('6.4');
  });
});

describe('the compare state', () => {
  it('toggles a deal, keeps at most two, and lets go of the first chosen when a third comes', () => {
    expect(nextPicks([], 'a')).toEqual(['a']);
    expect(nextPicks(['a'], 'b')).toEqual(['a', 'b']);
    expect(nextPicks(['a', 'b'], 'c')).toEqual(['b', 'c']);
    expect(nextPicks(['a', 'b'], 'a')).toEqual(['b']);
  });
});

describe('where the axis puts an amount', () => {
  it('is the log value up to $100, then one break wide, then the log value again from $10 million', () => {
    expect(AXIS_DECADES).toBe(9);
    expect(axisUnits(0)).toBe(0);
    expect(axisUnits(Math.log10(50))).toBeCloseTo(1.699, 3);
    expect(axisUnits(BREAK_FROM)).toBe(2);
    expect(axisUnits(BREAK_TO)).toBe(2 + BREAK_WIDTH);
    expect(axisUnits(Math.log10(35e6))).toBeCloseTo(3.544, 3);
    expect(axisUnits(13)).toBe(AXIS_DECADES);
  });

  it('runs linearly across the break, as the rail does, and never goes backwards', () => {
    expect(axisUnits(4.5)).toBeCloseTo(2.5, 5);
    let last = -1;
    for (let x = 0; x <= 13; x += 0.25) {
      expect(axisUnits(x)).toBeGreaterThan(last);
      last = axisUnits(x);
    }
    expect(axisFraction(13)).toBe(1);
  });
});

const { default: Layout } = await import('../Layout');
const { default: Journey } = await import('../Journey');
const out = renderToString(createElement(Layout, null, createElement(Journey, {})));
const start = out.indexOf('data-rc-chapter="deals"');
const deals = out.slice(start, out.indexOf('data-rc-end-panel', start));
const text = (s: string) =>
  s
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ');
const count = (s: string, re: RegExp) => s.match(re)?.length ?? 0;

describe('the deals chapter', () => {
  it('opens with its heading in ink, one sentence on the scale, and the four amounts as links to their tickets', () => {
    expect(deals).toMatch(/<h2 id="rc-deals-title" class="rc-shift rc-ink[^"]*"[^>]*>Transactions/);
    expect(text(deals)).toContain('on a logarithmic scale');
    for (const id of ['rmh-studios', 'nvidiamd', 'tibetan-buddhism', 'university-of-minnesota']) {
      expect(deals).toContain(`href="#${id}"`);
      expect(deals).toMatch(new RegExp(`<div id="${id}" class="rc-deals-pin"`));
    }
  });

  it('collapses the empty decades into one labelled break, and keeps the others', () => {
    expect(count(deals, /role="separator"/g)).toBe(1);
    expect(deals).toMatch(/role="separator" aria-label="No transactions from \$100 to \$10 million"/);
    expect(deals).toContain('data-x="2" data-x-end="7"');
    // Nine stretches: $1, $10, then $10 million to $1 trillion, and the end at $10 trillion.
    expect(count(deals, /class="[^"]*rc-deals-decade[ "]/g)).toBe(2 + 6 + 1);
    expect(text(deals)).not.toContain('No transactions in this range');
  });

  it('carries the coin columns, one compare chip per ticket and a polite status line', () => {
    expect(deals).toContain('rc-coins');
    expect(count(deals, /class="rc-glass rc-glass--chip rc-deals-compare"/g)).toBe(4);
    expect(deals).toMatch(/<button type="button" aria-pressed="false" aria-label="Compare AMD and Nvidia"/);
    expect(deals).toMatch(/<p class="rc-t-small rc-deals-status" role="status" aria-live="polite"/);
  });

  it('has the deal book, newest first, each row a link to its page', () => {
    const book = deals.slice(deals.indexOf('id="rc-deals-book-title"'));
    expect(book).toMatch(/^id="rc-deals-book-title"[^>]*>The deal book<\/h2>/);
    const order = ['November 19, 2026', 'November 13, 2026', 'November 7, 2026', 'September 24, 2026'].map((d) => book.indexOf(d));
    expect(order).toEqual([...order].sort((a, b) => a - b));
    for (const id of ['rmh-studios', 'nvidiamd', 'tibetan-buddhism', 'university-of-minnesota'])
      expect(book).toContain(`href="/rmh-capital/deals/${id}"`);
  });

  it('puts each deal view transition name once, and the one contact call at the close with no satire notice', () => {
    for (const id of ['rmh-studios', 'nvidiamd', 'tibetan-buddhism', 'university-of-minnesota'])
      expect(count(out, new RegExp(`rc-deal-${id}`, 'g'))).toBe(1);
    expect(count(deals, /href="\/rmh-capital\/contact"/g)).toBe(1);
    expect(deals).toMatch(/href="\/rmh-capital\/contact"[^>]*>(?:(?!<\/a>)[\s\S])*Discuss a transaction/);
    expect(deals).not.toContain('rc-notice');
    expect(text(deals)).not.toMatch(/work of fiction|work of satire|matter of record/i);
  });
});
