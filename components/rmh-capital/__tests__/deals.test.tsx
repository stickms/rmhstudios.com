// @vitest-environment node
/**
 * The Transactions chapter (journey/DealsChapter.tsx and journey/deals/): where the axis breaks, and what the
 * chapter's server HTML holds.
 */
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { BREAK_FROM, BREAK_TO, seenAt } from '../journey/deals/axis';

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

describe('where the axis breaks', () => {
  it('skips the five empty decades from $100 to $10 million', () => {
    expect(BREAK_FROM).toBe(2);
    expect(BREAK_TO).toBe(7);
  });
});

describe('what the rail names at a ticket stop', () => {
  const logs = { 'rmh-studios': Math.log10(50), 'tibetan-buddhism': Math.log10(35e6), 'university-of-minnesota': Math.log10(225e6), nvidiamd: Math.log10(955e9) };
  it('names the one ticket on screen at the first and last stops', () => {
    expect(seenAt(1, logs, true)).toEqual(['rmh-studios']);
    expect(seenAt(11, logs, true)).toEqual(['nvidiamd']);
  });
  it('names both tickets of the middle stop on a wide screen, whichever decade the stop is read at', () => {
    for (const x of [7, 8]) expect(seenAt(x, logs, true)).toEqual(['tibetan-buddhism', 'university-of-minnesota']);
  });
  it('names the one nearest ticket on a phone, which shows one ticket per stop', () => {
    expect(seenAt(7, logs, false)).toEqual(['tibetan-buddhism']);
    expect(seenAt(8, logs, false)).toEqual(['university-of-minnesota']);
  });
  it('names nothing across the empty stretch, where the rail prints the amount at that place', () => {
    expect(seenAt(4, logs, true)).toEqual([]);
    expect(seenAt(4, logs, false)).toEqual([]);
  });
});

const { default: Layout } = await import('../Layout');
const { default: Journey } = await import('../Journey');
const out = renderToString(createElement(Layout, null, createElement(Journey, {})));
const start = out.indexOf('data-rc-chapter="deals"');
const deals = out.slice(start, out.indexOf('data-rc-chapter="firm"', start));
const text = (s: string) =>
  s
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ');
const count = (s: string, re: RegExp) => s.match(re)?.length ?? 0;

const IDS = ['rmh-studios', 'nvidiamd', 'tibetan-buddhism', 'university-of-minnesota'];

describe('the transactions chapter', () => {
  it('opens with its word at the page title size in ink, no line explaining the figures, and the four amounts as links to their tickets', () => {
    expect(deals).toMatch(/<h2 id="rc-deals-title" class="rc-shift rc-ink[^"]*rc-t-display[^"]*"[^>]*>Transactions/);
    expect(text(deals)).not.toMatch(/Four transactions announced|from \$50 to/);
    for (const id of IDS) {
      expect(deals).toContain(`href="#${id}"`);
      expect(deals).toMatch(new RegExp(`<div id="${id}" class="rc-deals-pin"`));
    }
  });

  it('lists the four amounts largest first, in the DOM as well as on screen', () => {
    const lead = deals.slice(0, deals.indexOf('rc-deals-decade'));
    const order = ['nvidiamd', 'university-of-minnesota', 'tibetan-buddhism', 'rmh-studios'].map((id) => lead.indexOf(`href="#${id}"`));
    expect(order.every((i) => i > 0)).toBe(true);
    expect(order).toEqual([...order].sort((a, b) => a - b));
  });

  it('collapses the empty decades into one break with no words, and keeps the others', () => {
    expect(count(deals, /role="separator"/g)).toBe(1);
    expect(deals).toContain('data-x="2" data-x-end="7"');
    expect(deals).not.toMatch(/role="separator" aria-label="[^"]/);
    // Eight stretches: $10, then $10 million to $1 trillion, and the end at $10 trillion. The axis starts at $10: the
    // overview shows no piece of it.
    expect(count(deals, /class="[^"]*rc-deals-decade[ "]/g)).toBe(1 + 6 + 1);
    expect(deals.slice(0, deals.indexOf('rc-deals-decade'))).not.toContain('$1<');
  });

  it('hangs each published figure of a transaction off its staff, so none stands alone', () => {
    const pin = (id: string) => {
      const from = deals.indexOf(`<div id="${id}" class="rc-deals-pin"`);
      const rest = deals.slice(from + 10);
      const next = rest.search(/<div id="[a-z-]+" class="rc-deals-pin"|<div class="[^"]*rc-deals-decade/);
      return deals.slice(from, from + 10 + (next < 0 ? rest.length : next));
    };
    // $6.4 trillion hangs off the $955 billion staff. The $5 billion note (RMH Studios) would hang off the $225 million
    // one, 1.35 decades past it, where no desktop rest shows it: a desktop (the server's render) does not draw it, and a
    // phone does. The $1 to $20 billion client-assets range is not one of the four transactions and is not on the axis.
    expect(text(pin('university-of-minnesota'))).not.toContain('Market capitalization at pricing');
    expect(text(pin('nvidiamd'))).toContain('Combined equity value');
    expect(count(deals, /class="rc-deals-note"/g)).toBe(1);
    expect(deals).not.toContain('aria-hidden="true" class="rc-deals-note"');
    expect(deals).not.toContain('rc-deals-range');
    expect(text(deals)).not.toMatch(/Client assets|RMH Street|\$1.20/);
    // On a desktop the three smaller transactions share one stop and the largest has its own: two stretches are stops
    // (the first holds the smallest, from its own place on the axis), and with the book three rest at the edge.
    expect(count(deals, /data-rc-rest="edge"/g)).toBe(3);
    expect(count(deals, /rc-deals-decade[^>]*data-stop="1"/g)).toBe(2);
    expect(deals).toMatch(/rc-deals-decade[^>]*style="--rc-w:0\.30\d*"/);
  });

  it('reads the shared stop as the range of its three amounts and the largest as its own amount', async () => {
    const { readFileSync } = await import('node:fs');
    const src = readFileSync(new URL('../journey/DealsChapter.tsx', import.meta.url), 'utf8');
    expect(src).toContain("'ax-deals-range-r5'");
    expect(src).toContain("defaultValue: '{{a}} to {{b}}'");
    expect(src).toContain('const TOGETHER = 3;');
    // The $5 billion note is a phone's: a desktop does not render it.
    expect(src).toContain('if (capAtPricing && !desktop)');
  });

  it('has no coins, no compare tool, and nothing that explains the chart, the scale or the page', () => {
    expect(deals).not.toMatch(/rc-coins|rc-deals-compare|rc-deals-status|rc-deals-rig|rc-deals-bracket/);
    expect(deals).not.toContain('aria-live');
    const words = text(deals.slice(deals.indexOf('>')));
    expect(words).not.toMatch(/logarithmic|log scale|each step|ten times|times the size|Compare|No transactions (from|in)|Choose one more/i);
  });

  it('never says "deal" in what it shows, and calls the book All transactions', () => {
    const visible = text(deals.slice(deals.indexOf('>')));
    expect(visible).not.toMatch(/\bdeals?\b/i);
    const book = deals.slice(deals.indexOf('id="rc-deals-book-title"'));
    expect(book).toMatch(/^id="rc-deals-book-title"[^>]*>All transactions<\/h2>/);
    expect(deals).toMatch(/<h2 id="rc-deals-book-title" class="rc-shift rc-ink[^"]*rc-t-section/);
  });

  it('has the book, newest first, each row a link to its page', () => {
    const book = deals.slice(deals.indexOf('id="rc-deals-book-title"'));
    const order = ['November 19, 2026', 'November 13, 2026', 'November 7, 2026', 'September 24, 2026'].map((d) => book.indexOf(d));
    expect(order).toEqual([...order].sort((a, b) => a - b));
    for (const id of IDS) expect(book).toContain(`href="/rmh-capital/deals/${id}"`);
  });

  it('puts each transaction view transition name once, and has no contact call and no satire notice', () => {
    for (const id of IDS) expect(count(out, new RegExp(`rc-deal-${id}`, 'g'))).toBe(1);
    expect(count(deals, /href="\/rmh-capital\/contact"/g)).toBe(0);
    expect(deals).not.toContain('rc-notice');
    expect(text(deals)).not.toMatch(/work of fiction|work of satire|matter of record/i);
  });
});
