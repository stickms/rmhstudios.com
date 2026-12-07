// @vitest-environment node
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

const pathname = vi.hoisted(() => ({ value: '/rmh-capital' }));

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

interface MockLinkProps {
  to: string;
  params?: Record<string, string>;
  children?: ReactNode;
  search?: { type?: string };
  [attr: string]: unknown;
}
/** The router's link as an anchor: the path's params filled in, the router's own options dropped. */
function linkProps({ to, params, search, hash: _hash, viewTransition: _vt, activeProps: _ap, ...rest }: MockLinkProps) {
  return {
    ...rest,
    href:
      to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') +
      (search?.type ? `?type=${encodeURIComponent(search.type)}` : ''),
  };
}
vi.mock('@tanstack/react-router', () => ({
  // The real router marks every link to an ancestor of the address active; the mock marks them all, so a test sees
  // what the anchor does with it.
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    (p: MockLinkProps) =>
      createElement(Comp, { ...linkProps(p), 'aria-current': 'page', 'data-status': 'active' }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: pathname.value } }),
  Outlet: () => null,
}));
// Nothing animates on the server: the GSAP context is never created there.
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: Layout } = await import('../Layout');
const { default: HomePage } = await import('../HomePage');
const { default: FirmPage } = await import('../FirmPage');
const { default: StrategyPage } = await import('../StrategyPage');
const { default: HistoryPage } = await import('../HistoryPage');
const { default: GovernancePage } = await import('../GovernancePage');
const { default: BusinessesPage } = await import('../BusinessesPage');
const { BusinessPage } = await import('../BusinessPage');
const { default: DealsPage } = await import('../DealsPage');
const { DealPage } = await import('../DealPage');
const { default: InsightsPage } = await import('../InsightsPage');
const { ArticlePage } = await import('../ArticlePage');
const { default: CareersPage } = await import('../CareersPage');
const { default: ContactPage } = await import('../ContactPage');
const { CapitalNotFoundPage } = await import('../StatusPage');
const { BUSINESS_IDS, DEAL_IDS, INSIGHT_SLUGS } = await import('@/lib/rmh-capital/ids');

const html = (node: ReactNode) => renderToString(createElement(Layout, null, node));
/** Text a reader sees: tags out, entities decoded enough for the copy we check. */
const text = (s: string) =>
  s
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"')
    .replace(/\s+/g, ' ');

function expectReadable(out: string) {
  // Server HTML hides nothing: no inline hiding, no inert, no pinned state.
  expect(out).not.toMatch(/visibility:\s*hidden|opacity:\s*0[;"]/);
  expect(out).not.toContain('inert');
  expect(out).not.toContain('is-pinned');
  expect(out).toContain('class="rmhc-root"');
  expect(out).toContain('<main id="main">');
  expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
}

describe('server HTML', () => {
  it('renders the front hall with its heading, the six businesses, the transactions and the latest letters', () => {
    const out = html(createElement(HomePage));
    expectReadable(out);
    const s = text(out);
    expect(s).toContain('Capital, advisory, and intelligence across the full company arc');
    for (const id of BUSINESS_IDS) expect(out).toContain(`href="/rmh-capital/businesses/${id}"`);
    for (const id of DEAL_IDS) expect(out).toContain(`href="/rmh-capital/deals/${id}"`);
    expect(out).toContain('href="/rmh-capital/strategy"');
    expect(out).toContain('href="/rmh-capital/history"');
    expect(out).toContain('href="/rmh-capital/governance"');
  });

  it('prints the axis rail and the first readout in the server HTML of the first page', () => {
    pathname.value = '/rmh-capital';
    const out = html(createElement(HomePage));
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    expect(out).toContain('class="rc-rail"');
    expect(out).toContain('data-rc-scroller=""');
    // The readout is the first panel's tick, so nothing flashes on hydration; the count starts at the first stop.
    expect(out).toMatch(/data-rc-readout="">Overview</);
    expect(out).toMatch(/data-rc-count="" aria-hidden="true">1 \/ \d+</);
    expect(out).toMatch(/<span class="rc-rail-label">The company arc, then the firm<\/span>/);
    // The footer is the last panels of the track, before the rail.
    expect(out.indexOf('class="rc-footer"')).toBeGreaterThan(-1);
    expect(out.indexOf('class="rc-footer"')).toBeLessThan(out.indexOf('class="rc-rail"'));
  });

  it.each([
    ['firm', FirmPage],
    ['strategy', StrategyPage],
    ['history', HistoryPage],
    ['governance', GovernancePage],
    ['businesses', BusinessesPage],
    ['deals', DealsPage],
    ['insights', InsightsPage],
    ['careers', CareersPage],
  ])('renders /rmh-capital/%s complete and readable', (name, Page) => {
    pathname.value = `/rmh-capital/${name}`;
    const out = html(createElement(Page));
    expectReadable(out);
    expect(text(out).length).toBeGreaterThan(1500);
  });

  it('keeps the old hash links: each business and each tombstone keeps its id on the index pages', () => {
    const biz = html(createElement(BusinessesPage));
    for (const id of BUSINESS_IDS) expect(biz).toContain(`id="${id}"`);
    const deals = html(createElement(DealsPage));
    for (const id of DEAL_IDS) expect(deals).toContain(`id="${id}"`);
  });

  it.each(BUSINESS_IDS)('renders the business page %s', (id) => {
    const out = html(createElement(BusinessPage, { id }));
    expectReadable(out);
    expect(out).toContain('rel="prev"');
  });

  it.each(DEAL_IDS)('renders the transaction page %s', (id) => {
    const out = html(createElement(DealPage, { id }));
    expectReadable(out);
  });

  it.each(INSIGHT_SLUGS)('renders the article %s with its whole text', (slug) => {
    const out = html(createElement(ArticlePage, { slug }));
    expectReadable(out);
    expect(out).toContain('<article');
    expect(text(out).length).toBeGreaterThan(1500);
  });

  it('preselects a known inquiry type on the contact page and ignores an unknown one', () => {
    const known = html(createElement(ContactPage, { initialType: 'Venture Capital' }));
    expectReadable(known);
    expect(known).toMatch(/<option value="Venture Capital" selected="">/);
    const unknown = html(createElement(ContactPage, { initialType: '<script>' }));
    expect(unknown).not.toContain('&lt;script&gt;');
    expect(unknown).toMatch(/<option value="Investment Banking" selected="">/);
  });

  it('renders the not-found page inside the microsite', () => {
    const out = html(createElement(CapitalNotFoundPage));
    expect(text(out)).toContain('Off the chart.');
    expect(out).toContain('href="/rmh-capital"');
  });

  it('marks only the page being read as current, never the wordmark, and keeps the chrome out of the reading order', () => {
    pathname.value = '/rmh-capital/deals/nvidiamd';
    const out = html(createElement(DealPage, { id: 'nvidiamd' }));
    // The wordmark links home from every page: it is never current, whatever the router thinks.
    expect(out).toMatch(/<a [^>]*class="rc-brand"[^>]*>/);
    expect(out.match(/<a [^>]*class="rc-brand"[^>]*>/)![0]).not.toContain('aria-current');
    // Deals is the section the reader is in, not the page; nothing else in the page says current.
    expect(out).toMatch(/<a [^>]*aria-current="true"[^>]*>Deals<\/a>/);
    expect(out.match(/aria-current="page"/g)).toBeNull();
    expect(out).not.toContain('data-status');
    // One site footer, a landmark of its own; ticks are an echo of the panels, hidden from assistive tech.
    expect(out.match(/role="contentinfo"/g)?.length).toBe(1);
    expect(out).not.toMatch(/<span class="rc-tick rc-t-axis">/);
    pathname.value = '/rmh-capital/deals';
    expect(html(createElement(DealsPage))).toMatch(/<a [^>]*aria-current="page"[^>]*>Deals<\/a>/);
  });

  it('names each transaction slip by its parties and dates it with <time>', () => {
    const out = html(createElement(HomePage));
    const slips = out.match(/<a [^>]*class="rc-ticket[^"]*"[^>]*>/g) ?? [];
    expect(slips.length).toBe(DEAL_IDS.length);
    for (const a of slips) {
      const by = /aria-labelledby="([^"]+)"/.exec(a)?.[1];
      expect(by).toBeTruthy();
      expect(out).toContain(`id="${by}"`);
      expect(a).toMatch(/aria-describedby="[^"]+"/);
    }
    expect(out).toMatch(/<time id="[^"]+" class="rc-ticket-date rc-t-axis" dateTime="2026-11-19">November 19, 2026<\/time>/);
  });

  it('uses nothing from the main site UI', async () => {
    const { readdirSync, readFileSync } = await import('node:fs');
    const { join } = await import('node:path');
    const dir = join(process.cwd(), 'components/rmh-capital');
    const files = readdirSync(dir, { recursive: true, encoding: 'utf8' }).filter(
      (f) => /\.(tsx?|css)$/.test(f) && !f.includes('__tests__'),
    );
    for (const f of files) {
      const src = readFileSync(join(dir, f), 'utf8');
      expect(src, f).not.toMatch(/@\/components\/(ui|shell|feed|site|shared)\//);
      expect(src, f).not.toMatch(/@\/hooks\//);
      expect(src, f).not.toMatch(/var\(--site-/);
    }
  });
});
