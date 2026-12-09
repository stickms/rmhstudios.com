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
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
// Nothing animates on the server: the GSAP context is never created there.
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: Layout } = await import('../Layout');
const { default: Journey } = await import('../Journey');
const { default: StrategyPage } = await import('../StrategyPage');
const { default: HistoryPage } = await import('../HistoryPage');
const { default: GovernancePage } = await import('../GovernancePage');
const { BusinessPage } = await import('../BusinessPage');
const { DealPage } = await import('../DealPage');
const { default: InsightsPage } = await import('../InsightsPage');
const { ArticlePage } = await import('../ArticlePage');
const { default: CareersPage } = await import('../CareersPage');
const { default: ContactPage } = await import('../ContactPage');
const { CapitalNotFoundPage } = await import('../StatusPage');
const { BUSINESS_IDS, DEAL_IDS, INSIGHT_SLUGS } = await import('@/lib/rmh-capital/ids');

const html = (node: ReactNode) => renderToString(createElement(Layout, null, node));
/** The journey opened at a chapter, inside the layout. */
const journey = (chapter?: 'opening' | 'firm' | 'businesses' | 'deals') => html(createElement(Journey, { chapter }));
/** The layout with no page of its own, as the router renders it at `path`. */
const layoutAt = (path: string) => {
  pathname.value = path;
  return renderToString(createElement(Layout));
};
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
  expect(out).toContain('<main id="main" tabindex="-1">');
  expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
}

describe('server HTML', () => {
  it('renders the journey once: four chapters in order, one h1, and the content of the four old pages', () => {
    pathname.value = '/rmh-capital';
    const out = journey();
    expectReadable(out);
    expect(out.match(/class="rc-tape /g)?.length).toBe(1);
    expect(out.match(/data-rc-scroller=""/g)?.length).toBe(1);
    // One restoration id for the journey, whatever the address.
    expect(out).toContain('data-scroll-restoration-id="rc-journey"');
    const order = ['opening', 'firm', 'businesses', 'deals'].map((id) => out.indexOf(`data-rc-chapter="${id}"`));
    for (const i of order) expect(i).toBeGreaterThan(-1);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
    expect(out.match(/data-rc-chapter="/g)?.length).toBe(4);
    // Insights, Careers and Contact are pages, not chapters.
    expect(out).not.toMatch(/data-rc-chapter="(insights|careers|contact)"/);
    // The deals chapter keeps its deep ground and its sheet's scope.
    expect(out).toMatch(/<div class="rc-chapter rc-tone-deep rc-deals" data-rc-chapter="deals" data-path="\/rmh-capital\/deals"/);
    // The only h1 is the opening's; the firm, businesses and deals headings are h2s now.
    expect(out).toMatch(/<h1 [^>]*id="rc-home-title"/);
    for (const id of ['rc-firm-title', 'rc-bizs-title', 'rc-deals-title']) expect(out).toMatch(new RegExp(`<h2 id="${id}"`));
    const s = text(out);
    // Opening
    expect(s).toContain('Capital, advisory, and intelligence across the full company arc');
    expect(out).toContain('href="/rmh-capital/strategy"');
    expect(out).toContain('href="/rmh-capital/history"');
    expect(out).toContain('href="/rmh-capital/governance"');
    // Firm
    expect(s).toContain('A firm built around the client.');
    expect(s).toContain('The platform');
    expect(s).toContain('One client record');
    expect(s).toContain('Our principles');
    // Businesses: each station keeps the id the old in-page links used
    expect(s).toContain('Six businesses, from the first cheque to the last sale.');
    for (const id of BUSINESS_IDS) {
      expect(out).toContain(`id="${id}"`);
      expect(out).toContain(`href="/rmh-capital/businesses/${id}"`);
    }
    // Deals: the axis, every tombstone at its id, the deal book
    expect(s).toContain('Transactions');
    expect(s).toContain('The deal book');
    for (const id of DEAL_IDS) {
      expect(out).toContain(`id="${id}"`);
      expect(out).toContain(`href="/rmh-capital/deals/${id}"`);
    }
    // A view-transition name is unique in a document, or the browser skips the transition: one per business and deal.
    for (const id of BUSINESS_IDS) expect(out.match(new RegExp(`view-transition-name:rc-biz-${id}[;"]`, 'g'))?.length).toBe(1);
    for (const id of DEAL_IDS) expect(out.match(new RegExp(`view-transition-name:rc-deal-${id}[;"]`, 'g'))?.length).toBe(1);
  });

  it('prints the axis rail and the first readout in the server HTML of the journey', () => {
    pathname.value = '/rmh-capital';
    const out = journey();
    expect(out).toContain('class="rc-rail rc-glass rc-glass--bar"');
    // The readout is the first panel's tick, so nothing flashes on hydration; the count starts at the first stop.
    expect(out).toMatch(/data-rc-readout="">Overview</);
    expect(out).toMatch(/data-rc-count="" aria-hidden="true">1 \/ 23</);
    expect(out).toMatch(/<span class="rc-rail-label">Home<\/span>/);
    // The end panel is the track's last panel, before the rail, and nothing follows it in the track.
    const end = out.indexOf('data-rc-end-panel=""');
    expect(end).toBeGreaterThan(out.indexOf('data-rc-chapter="deals"'));
    expect(end).toBeLessThan(out.indexOf('class="rc-rail'));
    expect(out.slice(end, out.indexOf('class="rc-rail')).match(/data-rc-panel=""/g)).toBeNull();
    // The end panel holds the wordmark in ink, the hexagon mark (its still), the site index and the only satire notice.
    expect(out).toMatch(/<p [^>]*class="[^"]*rc-end-word[^"]*"[^>]*>(?:(?!<\/p>)[\s\S])*RMH(?:(?!<\/p>)[\s\S])*Capital/);
    expect(out).toMatch(/class="rc-scene rc-scene--square rc-endp-hex" data-rc-scene="hex"/);
    expect(out.match(/class="rc-notice /g)?.length ?? 0).toBeGreaterThanOrEqual(1);
    // Opened at the start: no chapter asks the browser to scroll to it.
    expect(out).not.toContain('scroll-initial-target');
  });

  it.each([
    // [chapter, rail label, first readout, stop count]: the opening is 1 stop, the firm 7 (four screens and the
    // four-item stack), businesses 7, deals 7 (a decade stretch rests only where a transaction stands, and its close is a stop of its own), the end panel 1: 23 in all.
    ['firm', 'Our firm', 'The firm', '2 / 23'],
    ['businesses', 'Stage of a company', 'Businesses', '9 / 23'],
    ['deals', 'US dollars, log scale', 'Overview', '16 / 23'],
  ] as const)('opens the journey at the %s chapter: its axis, its readout, the count so far', (id, label, readout, count) => {
    pathname.value = `/rmh-capital/${id}`;
    const out = journey(id);
    expectReadable(out);
    expect(out).toContain(`<span class="rc-rail-label">${label}</span>`);
    expect(out).toContain(`data-rc-readout="">${readout}<`);
    expect(out).toContain(`data-rc-count="" aria-hidden="true">${count}<`);
    // The browser opens the tape at the chapter on its first layout, before any script (scroll-initial-target).
    expect(out.match(/scroll-initial-target:nearest/g)?.length).toBe(1);
    expect(out).toMatch(new RegExp(`data-rc-chapter="${id}"[^>]*style="[^"]*scroll-initial-target:nearest`));
  });

  it('renders the journey in the layout at its four addresses, and the page itself everywhere else', () => {
    for (const [path, id] of [
      ['/rmh-capital', 'opening'],
      ['/rmh-capital/firm', 'firm'],
      ['/rmh-capital/businesses/', 'businesses'],
      ['/rmh-capital/deals', 'deals'],
    ] as const) {
      const out = layoutAt(path);
      expectReadable(out);
      expect(out.match(/data-rc-chapter="/g)?.length, path).toBe(4);
      if (id !== 'opening') expect(out).toMatch(new RegExp(`data-rc-chapter="${id}"[^>]*scroll-initial-target`));
    }
    for (const path of ['/rmh-capital/insights', '/rmh-capital/careers', '/rmh-capital/contact', '/rmh-capital/deals/nvidiamd']) {
      expect(layoutAt(path), path).not.toContain('data-rc-chapter');
    }
  });

  it('draws the hexagon mark: a ring and a centre dot', () => {
    const out = journey();
    expect(out).toContain('d="M50 4 90 27v46L50 96 10 73V27Zm0 20L27.5 37v26L50 76l22.5-13V37Z"');
    expect(out).toMatch(/<circle class="rc-mark-dot" cx="50" cy="50" r="7">/);
  });

  it('renders a stack with every item in order, an index of links and no inline motion', () => {
    pathname.value = '/rmh-capital/firm';
    const out = journey('firm');
    expect(out).toMatch(/<section id="platform" class="rc-panel rc-stack rc-stack--column[^"]*"[^>]*data-rc-stack="column"/);
    const ids = ['connector-record', 'connector-risk', 'connector-incentive', 'connector-sum'];
    let at = out.indexOf('class="rc-stack-col"');
    for (const id of ids) {
      const i = out.indexOf(`id="${id}"`);
      expect(i).toBeGreaterThan(at);
      at = i;
      expect(out).toContain(`href="#${id}"`);
    }
    expect(out).not.toMatch(/style="[^"]*translate/);
    expect(out).not.toContain('data-rc-seen');
  });

  it.each([
    ['strategy', StrategyPage],
    ['history', HistoryPage],
    ['governance', GovernancePage],
    ['insights', InsightsPage],
    ['careers', CareersPage],
  ])('renders /rmh-capital/%s complete and readable', (name, Page) => {
    pathname.value = `/rmh-capital/${name}`;
    const out = html(createElement(Page));
    expectReadable(out);
    expect(text(out).length).toBeGreaterThan(1500);
    expect(out).not.toContain('data-rc-chapter');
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
    expect(text(out)).toContain('Page not found');
    expect(out).toContain('href="/rmh-capital"');
    // The arc ribbon, with the six businesses named under it, each a link to its page.
    expect(out).toContain('rc-status-ribbon');
    for (const id of BUSINESS_IDS) expect(out).toContain(`href="/rmh-capital/businesses/${id}"`);
    expect(out.match(/class="rc-status-station-link/g)?.length).toBe(BUSINESS_IDS.length);
    expect(out.match(/work of satire/g)?.length).toBe(1);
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
    expect(journey('deals')).toMatch(/<a [^>]*aria-current="page"[^>]*>Deals<\/a>/);
  });

  it('names each transaction slip by its parties and dates it with <time>', () => {
    const out = journey();
    const slips = out.match(/<a [^>]*class="rc-ticket[^"]*"[^>]*>/g) ?? [];
    // One slip per deal, in the deals chapter; the opening has none.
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
