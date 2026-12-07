// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

// The front is server-rendered copy: every word has to be in the HTML before hydration. These tests render it with
// the router and the motion layer stubbed (GSAP only runs in effects, which SSR never calls).
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_m, name: string) => String(o?.[name] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({
    to,
    params,
    children,
    className,
  }: {
    to: string;
    params?: Record<string, string>;
    children?: unknown;
    className?: string;
  }) =>
    createElement(
      'a',
      { href: params ? to.replace(/\$(\w+)/g, (_m, k: string) => params[k] ?? '') : to, className },
      children as never,
    ),
  Outlet: () => null,
  useRouter: () => ({ invalidate: vi.fn() }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmhladder' } }),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn(), matchMedia: vi.fn() }, ScrollTrigger: {} }));

const { FRONT_PAGES, isFrontPage } = await import('@/lib/rmhladder/front-pages');
const { isFrontPath, isJobDetailPath } = await import('../site/nav');
const { EVIDENCE_POINTS, RELEVANCE_POINTS } = await import('../front/HowItWorksPage');
const { FrontPageView } = await import('../front/FrontPageView');
const { LandingPage } = await import('../front/LandingPage');
const geometry = await import('../front/carceri-geometry');
const { computeVerification } = await import('@/lib/rmhladder/verification');
const { DEFAULT_RELEVANCE_RULES } = await import('@/lib/rmhladder/scoring');

const text = (html: string) =>
  html
    .replace(/<!--.*?-->/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ');

describe('the front pages', () => {
  it('accepts exactly the three slugs, and nothing that only looks like one', () => {
    expect([...FRONT_PAGES]).toEqual(['how-it-works', 'rungs', 'faq']);
    for (const slug of FRONT_PAGES) expect(isFrontPage(slug)).toBe(true);
    for (const slug of ['jobs', 'pipeline', 'FAQ', 'faq/', '', 'toString', '__proto__'])
      expect(isFrontPage(slug)).toBe(false);
  });

  it('tells the front from the working app', () => {
    expect(isFrontPath('/rmhladder')).toBe(true);
    expect(isFrontPath('/rmhladder/')).toBe(true);
    expect(isFrontPath('/rmhladder/faq')).toBe(true);
    expect(isFrontPath('/rmhladder/jobs')).toBe(false);
    expect(isFrontPath('/rmhladder/faq/extra')).toBe(false);
    expect(isJobDetailPath('/rmhladder/jobs/abc')).toBe(true);
    expect(isJobDetailPath('/rmhladder/jobs')).toBe(false);
  });

  it.each(FRONT_PAGES)('renders /rmhladder/%s with its words and no main-site chrome', (page) => {
    const html = renderToString(createElement(FrontPageView, { page }));
    const words = text(html);
    expect(html).toContain('<h1');
    expect(words.length).toBeGreaterThan(800);
    // Nothing from the main site's UI kit or shell.
    expect(html).not.toMatch(/data-slot="(button|input|select|dialog)"/);
    expect(html).not.toContain('page-root');
  });

  it('answers ten questions on the FAQ, with no pricing', () => {
    const html = renderToString(createElement(FrontPageView, { page: 'faq' }));
    expect(html.match(/<details/g)).toHaveLength(10);
    expect(text(html)).not.toMatch(/\$\d|per month|pricing/i);
  });
});

describe('the landing page', () => {
  const html = renderToString(
    createElement(LandingPage, {
      data: {
        overview: { newThisWeek: 12, verifiedActive: 340, expiringSoon: 7, lastRun: null },
        topRows: [],
        expiringRows: [],
        isAdmin: false,
        isAuthenticated: false,
      },
    }),
  );

  it('renders the six rungs and the real counts on the server', () => {
    const words = text(html);
    expect(html.match(/class="lx-hero__rung[ "]/g)).toHaveLength(6);
    expect(words).toContain('340');
    expect(words).toContain('12');
  });

  it('leaves nothing hidden for the motion layer to reveal', () => {
    expect(html).not.toMatch(/opacity:\s*0[;"]/);
    expect(html).not.toMatch(/visibility:\s*hidden/);
  });
});

describe('the method copy is held to the pipeline', () => {
  const base = {
    fetched: true,
    apiSource: false,
    companyMatch: false,
    titleMatch: false,
    usConfirmed: false,
    applyPresent: false,
    reqIdPresent: false,
    closedLanguage: false,
    blocked: false,
    isSearchResultsPage: false,
    companyName: 'Co',
    jobTitle: 'Analyst',
    platform: 'greenhouse',
  };
  const confidence = (patch: Partial<typeof base>) => computeVerification({ ...base, ...patch }).confidence;
  const floor = confidence({});

  it('quotes the verification points computeVerification adds', () => {
    expect(floor).toBe(EVIDENCE_POINTS.pageOnly + EVIDENCE_POINTS.noClosedLanguage);
    expect(confidence({ apiSource: true }) - floor).toBe(EVIDENCE_POINTS.officialFeed - EVIDENCE_POINTS.pageOnly);
    expect(confidence({ titleMatch: true }) - floor).toBe(EVIDENCE_POINTS.title);
    expect(confidence({ companyMatch: true }) - floor).toBe(EVIDENCE_POINTS.company);
    expect(confidence({ usConfirmed: true }) - floor).toBe(EVIDENCE_POINTS.us);
    expect(confidence({ applyPresent: true }) - floor).toBe(EVIDENCE_POINTS.apply);
    expect(confidence({ reqIdPresent: true }) - floor).toBe(EVIDENCE_POINTS.requisition);
  });

  it('quotes the relevance weights scoring.ts ships', () => {
    const weight = (key: string) => DEFAULT_RELEVANCE_RULES.find((r) => r.key === key)?.weight;
    expect(weight('geo:us')).toBe(RELEVANCE_POINTS.us);
    expect(weight('geo:remote_us')).toBe(RELEVANCE_POINTS.remoteUs);
    expect(weight('program:summer_analyst')).toBe(RELEVANCE_POINTS.summerAnalyst);
    expect(weight('program:internship')).toBe(RELEVANCE_POINTS.internship);
    expect(weight('company:target')).toBe(RELEVANCE_POINTS.targetCompany);
    expect(weight('recency:7d')).toBe(RELEVANCE_POINTS.recent);
    expect(weight('deadline:14d')).toBe(RELEVANCE_POINTS.deadline);
    expect(weight('user:watchlist')).toBe(RELEVANCE_POINTS.watchlist);
    expect(weight('user:city')).toBe(RELEVANCE_POINTS.city);
  });
});

describe('the Carceri plate', () => {
  it('is drawn the same on the server and the client', () => {
    expect(geometry.stair()).toEqual(geometry.stair());
    expect(geometry.portal(2.05)).toEqual(geometry.portal(2.05));
    expect(geometry.chain(100, 0, 6)).toBe(geometry.chain(100, 0, 6));
  });

  it('recedes toward the vanishing point', () => {
    const [nearX] = geometry.project(0, 0, geometry.PORTAL_DEPTHS[0]);
    const [farX] = geometry.project(0, 0, geometry.PORTAL_DEPTHS[geometry.PORTAL_DEPTHS.length - 1]!);
    expect(Math.abs(farX - geometry.VP.x)).toBeLessThan(Math.abs(nearX - geometry.VP.x));
  });

  it('prints only finite coordinates', () => {
    const paths = [
      geometry.orthogonals(),
      geometry.gallery(),
      geometry.vaultBand(1, 2.05),
      ...Object.values(geometry.stair()),
    ];
    for (const d of paths) expect(String(d)).not.toMatch(/NaN|Infinity/);
  });
});
