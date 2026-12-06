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
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({
    to,
    params,
    children,
    className,
    id,
    rel,
    search,
  }: {
    to: string;
    params?: Record<string, string>;
    children?: ReactNode;
    className?: string;
    id?: string;
    rel?: string;
    search?: { type?: string };
  }) =>
    createElement(
      'a',
      {
        href:
          to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') +
          (search?.type ? `?type=${encodeURIComponent(search.type)}` : ''),
        className,
        id,
        rel,
      },
      children,
    ),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: pathname.value } }),
  Outlet: () => null,
}));
// Nothing animates on the server: the GSAP context is never created there.
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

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
  // The Genie's empty slice holder is inert by design (it holds copies only while the warp runs); no content is.
  expect(out.replace(/<div class="vfx-genie-slices"[^>]*><\/div>/g, '')).not.toContain('inert');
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

  it('renders a not-found room inside the Palazzo', () => {
    const out = html(createElement(CapitalNotFoundPage));
    expect(text(out)).toContain('No such room in the Palazzo.');
    expect(out).toContain('href="/rmh-capital"');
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
