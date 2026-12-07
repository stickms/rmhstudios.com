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

const { FRONT_PAGES, isFrontPage } = await import('@/lib/rmhladder/front-pages');
const { isFrontPath, isJobDetailPath } = await import('../site/nav');
const { EVIDENCE_POINTS, RELEVANCE_POINTS } = await import('../front/HowItWorksPage');
const { FrontPageView } = await import('../front/FrontPageView');
const { LandingPage } = await import('../front/LandingPage');
const { RUNG_ORDER } = await import('../front/RungsPage');
const { marksOf } = await import('../front/FaqPage');
const { nextRun, countdown } = await import('../front/next-run');
const { litRung } = await import('../site/nav');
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

  it('prints the real counts and the method steps on the server', () => {
    const words = text(html);
    expect(words).toContain('340');
    expect(words).toContain('12');
    expect(words).toContain('Read the source');
  });

  it('prints the designed empty board when there are no rows', () => {
    expect(text(html)).toContain('Nothing on the board yet');
  });

  it('leaves nothing hidden for a script to reveal', () => {
    expect(html).not.toMatch(/opacity:\s*0[;"]/);
    expect(html).not.toMatch(/visibility:\s*hidden/);
  });
});

describe('the board clock', () => {
  it('runs at 11:00 and 23:00 UTC', () => {
    expect(nextRun(new Date('2026-12-07T10:00:00Z')).toISOString()).toBe('2026-12-07T11:00:00.000Z');
    expect(nextRun(new Date('2026-12-07T11:00:00Z')).toISOString()).toBe('2026-12-07T23:00:00.000Z');
    expect(nextRun(new Date('2026-12-07T23:30:00Z')).toISOString()).toBe('2026-12-08T11:00:00.000Z');
    expect(countdown(new Date('2026-12-07T09:54:00Z'))).toBe('01:06');
  });
});

describe('the exam paper', () => {
  it('counts a mark per sentence', () => {
    expect(marksOf('One. Two! Three?')).toBe(3);
    expect(marksOf('A single sentence with 3.5 in it.')).toBe(1);
  });
});

describe('the rail mark', () => {
  it('lights the rung of the page you are on', () => {
    expect(litRung('/rmhladder/jobs')).toBe(1);
    expect(litRung('/rmhladder/offers/')).toBe(7);
    expect(RUNG_ORDER).toHaveLength(7);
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
