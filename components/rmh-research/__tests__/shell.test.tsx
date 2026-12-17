// @vitest-environment node
/**
 * The shell's contracts (FINAL.md sections 1, 7 and 13):
 *  - every RMH Research route says which kind of thing it shows (object, concept, function or none), so a new route
 *    cannot land outside the notation unnoticed, and the head lights the right section for it;
 *  - the running head marks the current section with `aria-current`, names the sections as words, and writes the
 *    site's Light and Motion settings without keeping its own copy;
 *  - the colophon's cost is measured from what the browser fetched, never estimated, and names only keyless sources.
 * A regression in the first two strands a reader on a page whose head points somewhere else; in the third the page
 * misstates what it cost or where its data came from.
 */
import { readdirSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { createElement, type ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const router = vi.hoisted(() => ({ routeId: '/rmh-research/' as string, pathname: '/rmh-research' }));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string; [k: string]: unknown }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));

vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, params: _p, search: _s, ...rest }: { to: string; children?: ReactNode; [k: string]: unknown }) =>
    createElement('a', { href: to, ...rest }, children),
  Outlet: () => createElement('p', { id: 'outlet' }, 'the page'),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: router.pathname }, matches: [{ routeId: '__root__' }, { routeId: router.routeId }] }),
  useRouter: () => ({ subscribe: () => () => undefined }),
}));

vi.mock('@/components/Providers', () => ({ useSession: () => ({ data: null }) }));
vi.mock('@/components/rmh-research/Composer', () => ({ Composer: () => null }));

const { KIND_OF, SECTION_OF, SECTIONS, pageKeyFor, LEGACY_KEYS } = await import('@/components/rmh-research/page-keys');
const { Bar, Foot, FallsUnder } = await import('@/components/rmh-research/chrome');
const { summariseResources, latestReads, kilobytes } = await import('@/components/rmh-research/colophon');
const Layout = (await import('@/components/rmh-research/Layout')).default;

/** Route ids the router gives each file under app/routes/rmh-research (index files end in a slash). */
function routeIds(): string[] {
  const root = join(process.cwd(), 'app/routes/rmh-research');
  const out: string[] = [];
  const walk = (dir: string) => {
    for (const name of readdirSync(dir)) {
      const full = join(dir, name);
      if (statSync(full).isDirectory()) walk(full);
      else if (name.endsWith('.tsx')) {
        const rel = relative(root, full).replace(/\.tsx$/, '');
        out.push(`/rmh-research/${rel === 'index' ? '' : rel.replace(/(^|\/)index$/, '$1')}`);
      }
    }
  };
  walk(root);
  return out;
}

describe('page keys: every page says its kind', () => {
  it('maps every RMH Research route to a page key; only the archive redirect is left as other', () => {
    const unknown = routeIds().filter((id) => pageKeyFor(id) === 'other');
    expect(unknown).toEqual(['/rmh-research/archive']);
  });

  it('marks papers, researchers and the reader as objects, searches and lists as concepts, the r-index a function', () => {
    expect([KIND_OF.paper, KIND_OF.author, KIND_OF.reader]).toEqual(['object', 'object', 'object']);
    expect([KIND_OF.search, KIND_OF.fields, KIND_OF.field, KIND_OF.authors, KIND_OF.library]).toEqual(
      Array(5).fill('concept'),
    );
    expect(KIND_OF.rindex).toBe('function');
    expect(KIND_OF.home).toBe('none');
    for (const key of LEGACY_KEYS) expect(KIND_OF[key]).toBe('none');
  });

  it('gives the Reader and the Register their own sections, in the order the head names them', () => {
    expect(SECTIONS).toEqual(['search', 'fields', 'register', 'rindex', 'reader', 'library']);
    expect(SECTION_OF.reader).toBe('reader');
    expect(SECTION_OF.authors).toBe('register');
    expect(SECTION_OF.author).toBe('register');
    expect(SECTION_OF.paper).toBe('search');
    expect(SECTION_OF.home).toBeUndefined();
  });
});

describe('the running head', () => {
  beforeEach(() => {
    router.pathname = '/rmh-research/authors/A123';
  });

  it('marks only the current section with aria-current, as words with no numbered codes', () => {
    const out = renderToString(createElement(Bar, { page: 'author' }));
    const current = [...out.matchAll(/<a[^>]*aria-current="page"[^>]*>([^<]*)<\/a>/g)].map((m) => m[1]);
    expect(current).toEqual(['Register']);
    expect(out).toContain('href="/rmh-research/read"');
    for (const word of ['Search', 'Fields', 'Register', 'r-index', 'Reader', 'Library']) expect(out).toContain(`>${word}</a>`);
    expect(out).not.toMatch(/>0[1-6]</);
  });

  it('marks nothing on home, which is in no section', () => {
    expect(renderToString(createElement(Bar, { page: 'home' }))).not.toContain('aria-current');
  });

  it('writes Light and Motion as words that link to Settings, with both states for the stylesheet to choose', () => {
    const out = renderToString(createElement(Bar, { page: 'search' }));
    expect(out.match(/href="\/settings\/appearance"/g)).toHaveLength(2);
    for (const cls of ['rr-when-day', 'rr-when-night', 'rr-when-moving', 'rr-when-still']) expect(out).toContain(cls);
    expect(out).not.toContain('aria-pressed');
  });

  it('offers Index as a word with its state, and Sign in back to this page', () => {
    const out = renderToString(createElement(Bar, { page: 'search' }));
    expect(out).toMatch(/<button[^>]*aria-expanded="false"[^>]*aria-controls="rr-index"[^>]*>Index<\/button>/);
    expect(out).toContain(`href="/login?callbackURL=${encodeURIComponent('/rmh-research/authors/A123')}"`);
  });
});

describe('the layout', () => {
  it('writes the page key and its kind on the root', () => {
    router.routeId = '/rmh-research/paper/$paperId';
    const out = renderToString(createElement(Layout));
    expect(out).toMatch(/class="rr" data-rr-page="paper" data-rr-kind="object"/);
    expect(out).toContain('the page');
  });

  it('keeps the legacy pages inside .rmhr-root, under the new head and colophon', () => {
    router.routeId = '/rmh-research/psychology';
    const out = renderToString(createElement(Layout));
    expect(out).toContain('data-rr-kind="none"');
    expect(out).toMatch(/class="rmhr-root" data-rmhr-page="psychology"/);
    expect(out).toContain('class="rr-bar"');
    expect(out).toContain('class="rr-foot"');
  });

  it('draws no running head and no colophon on home, which fills the screen, and keeps the skip link and main', () => {
    router.routeId = '/rmh-research/';
    const out = renderToString(createElement(Layout));
    expect(out).toMatch(/class="rr" data-rr-page="home" data-rr-kind="none"/);
    expect(out).not.toContain('class="rr-bar"');
    expect(out).not.toContain('class="rr-foot"');
    expect(out).toMatch(/<a class="rr-skip" href="#main">/);
    expect(out).toMatch(/<main id="main"/);
    expect(out).toContain('the page');
  });

  it('renders a status page with no kind', () => {
    const out = renderToString(createElement(Layout, null, createElement('p', null, 'missing')));
    expect(out).toMatch(/data-rr-page="status" data-rr-kind="none"/);
  });

  it('draws its chrome once when the not-found page wraps itself in a second layout inside the first', () => {
    // An unknown address renders the route's notFoundComponent (a layout around the page) in the layout's Outlet.
    router.routeId = '/rmh-research/';
    const inner = createElement(Layout, null, createElement('p', null, 'missing'));
    const out = renderToString(createElement(Layout, null, inner));
    expect(out.match(/class="rr-bar"/g)).toHaveLength(1);
    expect(out.match(/class="rr-foot"/g)).toHaveLength(1);
    expect(out.match(/id="main"/g)).toHaveLength(1);
    expect(out).toContain('missing');
    expect(out).toMatch(/data-rr-page="status"/);
  });
});

describe('the colophon', () => {
  const entry = (name: string, startTime: number, more: Record<string, unknown> = {}) => ({
    name,
    entryType: 'resource',
    initiatorType: 'fetch',
    startTime,
    transferSize: 1000,
    encodedBodySize: 900,
    ...more,
  });

  it('counts requests, bytes, fonts and pictures from what the browser fetched since the page began', () => {
    const cost = summariseResources(
      [
        { name: 'https://x/rmh-research', entryType: 'navigation', startTime: 0, transferSize: 20_000 },
        entry('https://x/fonts/literata-latin-wght-normal.woff2', 10, { initiatorType: 'css', transferSize: 0, encodedBodySize: 52_496 }),
        entry('https://x/api/research/search?q=crispr', 20),
        entry('https://x/plate.webp', 30, { initiatorType: 'img' }),
        entry('https://x/mark', 40, { initiatorType: 'img' }),
        { name: 'paint', entryType: 'paint', startTime: 5 },
      ],
      0,
    );
    expect(cost).toEqual({ requests: 5, bytes: 23_000, fonts: 1, fontBytes: 52_496, images: 2 });
  });

  it('counts a later page from the start of its own navigation', () => {
    const entries = [entry('https://x/api/research/work?id=W1', 100), entry('https://x/api/research/search', 900)];
    expect(summariseResources(entries, 500).requests).toBe(1);
  });

  it('rounds kilobytes up from zero, so a request is never written as 0 KB', () => {
    expect([kilobytes(0), kilobytes(200), kilobytes(52_496)]).toEqual([0, 1, 51]);
  });

  it('names each source once with the latest time it was read', () => {
    expect(
      latestReads([
        { source: 'OpenAlex', readAt: '2026-12-13T14:02:00Z' },
        { source: 'PubMed', readAt: '2026-12-13T14:01:00Z' },
        { source: 'OpenAlex', readAt: '2026-12-13T14:05:00Z' },
      ]),
    ).toEqual([
      { source: 'OpenAlex', readAt: '2026-12-13T14:05:00Z' },
      { source: 'PubMed', readAt: '2026-12-13T14:01:00Z' },
    ]);
  });

  it('names every keyless source, links the sources page, and links to none that needs an account or an email', () => {
    const out = renderToString(createElement(Foot));
    for (const s of ['OpenAlex', 'PubMed', 'Crossref', 'Europe PMC', 'arXiv', 'DataCite', 'OpenCitations', 'ROR', 'Wikidata']) expect(out).toContain(s);
    expect(out).not.toMatch(/unpaywall|semanticscholar|orcid\.org|core\.ac\.uk|adsabs|scholar\.google/i);
    expect(out).toContain('href="/rmh-research/sources"');
    // nothing is measured on the server, so no figure is printed for the cost
    expect(out).not.toContain('rr-foot-cost');
  });
});

describe('Falls under', () => {
  it('is a list of the concepts in order, with the strokes left to the stylesheet', () => {
    const out = renderToString(
      createElement(FallsUnder, null, createElement('a', { href: '/f' }, 'Computer Science'), createElement('a', { href: '/t' }, 'Artificial Intelligence')),
    );
    expect(out).toMatch(/<nav class="rr-under" aria-label="Concepts it falls under">/);
    expect(out.match(/<li>/g)).toHaveLength(2);
  });
});
