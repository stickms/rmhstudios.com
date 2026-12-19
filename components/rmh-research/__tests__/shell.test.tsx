// @vitest-environment node
/**
 * The shell's contracts:
 *  - every RMH Research route has a page key, so a new route cannot land outside the room unnoticed, and the sheet
 *    marks the right section for it;
 *  - every page but home is a sheet of paper held in the room, with its own head and foot and no bar or footer; the
 *    foot marks the current section with `aria-current`, names the sections as words, and writes the site's Light
 *    and Motion settings without keeping its own copy;
 *  - the foot names only keyless sources.
 * A regression in the first two strands a reader on a sheet that points somewhere else, or with no way back to the
 * room; in the third the page misstates where its data came from.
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
  // the layout catches a failing page on its sheet; here nothing fails
  CatchBoundary: ({ children }: { children?: ReactNode }) => children,
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: router.pathname }, matches: [{ routeId: '__root__' }, { routeId: router.routeId }] }),
  useRouter: () => ({ subscribe: () => () => undefined, navigate: () => undefined }),
  useNavigate: () => () => undefined,
}));

vi.mock('@/components/Providers', () => ({ useSession: () => ({ data: null }) }));
// the head's search field is drawn by the kit; here it is a stand-in with the form's role
vi.mock('@/components/rmh-research/paper/AskField', () => ({
  AskField: () => createElement('form', { role: 'search' }),
}));

const { SECTION_OF, SECTIONS, pageKeyFor } = await import('@/components/rmh-research/page-keys');
const { SheetHead, SheetFoot } = await import('@/components/rmh-research/sheet-chrome');
const Layout = (await import('@/components/rmh-research/Layout')).default;
const { RoomContext } = await import('@/components/rmh-research/silo/RoomHost');
const { default: StackNav } = await import('@/components/rmh-research/paper/StackNav');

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

describe('page keys: every route has one', () => {
  it('maps every RMH Research route to a page key; only the two redirects are left as other', () => {
    const unknown = routeIds().filter((id) => pageKeyFor(id) === 'other');
    expect(unknown.sort()).toEqual(['/rmh-research/archive', '/rmh-research/credits']);
  });

  it('gives the Reader and the Register their own sections, in the order the head names them', () => {
    expect(SECTIONS).toEqual(['search', 'fields', 'register', 'reports', 'reader', 'library']);
    expect(SECTION_OF.reader).toBe('reader');
    expect(SECTION_OF.authors).toBe('register');
    expect(SECTION_OF.author).toBe('register');
    expect(SECTION_OF.paper).toBe('search');
    expect([SECTION_OF.sources, SECTION_OF.psychology, SECTION_OF.leak, SECTION_OF.optimization]).toEqual(Array(4).fill('reports'));
    expect([SECTION_OF.topic, SECTION_OF.rindex]).toEqual(['fields', 'register']);
    expect(SECTION_OF.home).toBeUndefined();
  });
});

/** A route id for each page key, so the layout can be rendered as every kind of page. */
const ROUTE_OF: Record<string, string> = {
  home: '/rmh-research/',
  search: '/rmh-research/search',
  paper: '/rmh-research/paper/$paperId',
  authors: '/rmh-research/authors/',
  author: '/rmh-research/authors/$authorId',
  fields: '/rmh-research/fields/',
  field: '/rmh-research/fields/$fieldId',
  topic: '/rmh-research/topics',
  rindex: '/rmh-research/r-index',
  reader: '/rmh-research/read/$paperId',
  library: '/rmh-research/library',
  sources: '/rmh-research/sources',
  psychology: '/rmh-research/psychology',
  leak: '/rmh-research/reports/feature-leak',
  optimization: '/rmh-research/reports/optimization',
  other: '/rmh-research/archive',
};

/** A class token `rr-bar…` or `rr-foot…`: the bar and the footer the room replaced. */
const OLD_CHROME = /class="(?:[^"]* )?rr-(?:bar|foot)[" -]/;

describe('the sheet head and foot', () => {
  beforeEach(() => {
    router.pathname = '/rmh-research/authors/A123';
  });

  it('marks only the current section with aria-current in the foot, as words with no numbered codes', () => {
    const out = renderToString(createElement(SheetFoot, { page: 'author' }));
    const current = [...out.matchAll(/<a[^>]*aria-current="page"[^>]*>([^<]*)<\/a>/g)].map((m) => m[1]);
    expect(current).toEqual(['Researchers']);
    for (const word of ['Search', 'Fields', 'Researchers', 'Reports', 'Free to read', 'Library']) expect(out).toContain(`>${word}</a>`);
    expect(out).not.toMatch(/>0[1-6]</);
  });

  it('marks nothing on a page that is in no section', () => {
    expect(renderToString(createElement(SheetFoot, { page: 'other' }))).not.toContain('aria-current');
    expect(renderToString(createElement(SheetHead, { page: 'author' }))).not.toContain('aria-current');
  });

  it('writes Light and Motion as words that link to Settings, with both states for the stylesheet to choose', () => {
    const out = renderToString(createElement(SheetFoot, { page: 'search' }));
    expect(out.match(/href="\/settings\/appearance"/g)).toHaveLength(2);
    for (const cls of ['pp-when-day', 'pp-when-night', 'pp-when-moving', 'pp-when-still']) expect(out).toContain(cls);
    expect(out).not.toContain('aria-pressed');
  });

  it('offers Sign in back to this page', () => {
    const out = renderToString(createElement(SheetFoot, { page: 'search' }));
    expect(out).toContain(`href="/login?callbackURL=${encodeURIComponent('/rmh-research/authors/A123')}"`);
  });

  it('names the lobby by its own name in the head of a sheet opened by its address, with one search field', () => {
    const out = renderToString(createElement(SheetHead, { page: 'author' }));
    expect(out).toMatch(/<a[^>]*href="\/rmh-research"[^>]*class="pp-head-section">RMH Research</);
    expect(out).not.toContain('Researchers');
    expect(out).toContain('role="search"');
  });

  it('names the place a sheet was taken from, and links there', () => {
    router.pathname = '/rmh-research/paper/W2741809807';
    const from = (place: unknown) =>
      renderToString(
        createElement(RoomContext.Provider, { value: { stack: { current: place } } as never }, createElement(StackNav, { part: 'from', fallback: createElement('i', null, 'lobby') })),
      );
    const taken = {
      id: '/rmh-research/fields/mathematics',
      title: 'Mathematics',
      sheets: [{ role: 'leaf', target: { kind: 'paper', workId: 'W2741809807' }, record: { id: 'p1', kind: 'Paper', title: 'A paper', meta: '' } }],
    };
    expect(from(taken)).toMatch(/<a class="pp-head-section" href="\/rmh-research\/fields\/mathematics"[^>]*><bdi dir="auto">Mathematics<\/bdi><\/a>/);
    // a place that does not hold this sheet is not where it was taken from
    expect(from({ ...taken, sheets: [] })).toBe('<i>lobby</i>');
    expect(from(null)).toBe('<i>lobby</i>');
  });

  it('says the lobby, not Home or the section, on a section index, and keeps one search field there', () => {
    const out = renderToString(createElement(SheetHead, { page: 'authors' }));
    expect(out).toMatch(/class="pp-head-section">RMH Research</);
    expect(out).not.toContain('Researchers');
    // the sheet's own "Find a researcher" is the one field; the search sheet likewise
    expect(out).not.toContain('role="search"');
    expect(renderToString(createElement(SheetHead, { page: 'search' }))).not.toContain('role="search"');
    expect(renderToString(createElement(SheetHead, { page: 'fields' }))).toMatch(/class="pp-head-section">RMH Research</);
  });

  it('writes the home word where a page is in no section', () => {
    const out = renderToString(createElement(SheetHead, { page: 'other' }));
    expect(out).toMatch(/class="pp-head-section">RMH Research</);
  });

  it('has no search field in the head of the search page, which is the field', () => {
    expect(renderToString(createElement(SheetHead, { page: 'search' }))).not.toContain('role="search"');
  });
});

describe('the layout', () => {
  it('writes the page key and the held phase on the root', () => {
    router.routeId = '/rmh-research/paper/$paperId';
    const out = renderToString(createElement(Layout));
    expect(out).toMatch(/class="rr" data-rr-page="paper" data-room-phase="held"/);
    expect(out).toContain('the page');
  });

  it('orders the root as skip link, room, then main holding one sheet: head, corner, page, foot', () => {
    router.routeId = '/rmh-research/fields/';
    const out = renderToString(createElement(Layout));
    const order = ['class="rr-skip"', 'class="room-host"', '<main id="main"', 'class="rr-paper"', 'class="pp-head"', 'class="rr-paper-tab"', 'class="rr-paper-page"', 'id="outlet"', 'class="pp-foot"', 'class="rr-paper-veil"', '</main>'];
    const at = order.map((mark) => out.indexOf(mark));
    expect(at.every((i) => i >= 0), JSON.stringify(at)).toBe(true);
    expect([...at].sort((a, b) => a - b)).toEqual(at);
  });

  it('sets the reports on the sheet with one foot and no bar or footer', () => {
    router.routeId = '/rmh-research/psychology';
    const out = renderToString(createElement(Layout));
    expect(out).toMatch(/class="rr" data-rr-page="psychology"/);
    expect(out).not.toMatch(OLD_CHROME);
    expect(out.match(/class="pp-foot"/g)).toHaveLength(1);
  });

  it('draws no sheet on home, which is the room itself, and keeps the skip link and main', () => {
    router.routeId = '/rmh-research/';
    const out = renderToString(createElement(Layout));
    expect(out).toMatch(/class="rr" data-rr-page="home" data-room-phase="room"/);
    expect(out).not.toContain('rr-paper');
    expect(out).toMatch(/<a class="rr-skip" href="#main">/);
    expect(out).toMatch(/<main id="main"/);
    expect(out).toContain('the page');
  });

  it('has no bar and no footer on any page, and carries the NCBI and arXiv notices on every held sheet', () => {
    for (const key of [...Object.keys(ROUTE_OF), 'status']) {
      const status = key === 'status';
      if (!status) router.routeId = ROUTE_OF[key];
      const out = renderToString(status ? createElement(Layout, null, createElement('p', null, 'missing')) : createElement(Layout));
      expect(out, key).toContain(`data-rr-page="${key}"`);
      expect(out, key).not.toMatch(OLD_CHROME);
      if (key === 'home') continue;
      expect(out, key).toContain('data-room-phase="held"');
      expect(out.match(/class="rr-paper"/g), key).toHaveLength(1);
      expect(out, key).toContain('PubMed records come from the U.S. National Library of Medicine.');
      expect(out, key).toContain('Thank you to arXiv for use of its open access interoperability.');
      expect(out, key).toContain('pp-head-section');
    }
  });

  it('renders a status page under its own key', () => {
    const out = renderToString(createElement(Layout, null, createElement('p', null, 'missing')));
    expect(out).toMatch(/data-rr-page="status"/);
  });

  it('draws its sheet once when the not-found page wraps itself in a second layout inside the first', () => {
    // An unknown address renders the route's notFoundComponent (a layout around the page) in the layout's Outlet.
    router.routeId = '/rmh-research/';
    const inner = createElement(Layout, null, createElement('p', null, 'missing'));
    const out = renderToString(createElement(Layout, null, inner));
    expect(out.match(/class="pp-head"/g)).toHaveLength(1);
    expect(out.match(/class="pp-foot"/g)).toHaveLength(1);
    expect(out.match(/id="main"/g)).toHaveLength(1);
    expect(out).toContain('missing');
    expect(out).toMatch(/data-rr-page="status"/);
  });
});

describe('the foot', () => {
  it('names every keyless source, links the sources page, and links to none that needs an account or an email', () => {
    const out = renderToString(createElement(SheetFoot, { page: 'search' }));
    for (const s of ['OpenAlex', 'PubMed', 'Crossref', 'Europe PMC', 'arXiv', 'DataCite', 'OpenCitations', 'ROR', 'Wikidata']) expect(out).toContain(s);
    expect(out).not.toMatch(/unpaywall|semanticscholar|orcid\.org|core\.ac\.uk|adsabs|scholar\.google/i);
    expect(out).toContain('href="/rmh-research/sources"');
  });
});
