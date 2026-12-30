/**
 * The site shell (Steel section 9, 8.1; plan 15.1): it renders complete with no client hooks of its own, the sidebar
 * lists the sections as words ("You" is its account row), and the planet is plain links and one button with
 * `aria-expanded`. The suite is `node` (no DOM), so markup is asserted through `renderToString`, the
 * keyboard rules through the pure functions the component delegates to, and the motion contract through the stylesheet.
 * `testing/e2e/site-rest.mjs` drives the real thing in a browser.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createElement, type ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { describe, expect, it, vi } from 'vitest';

const state = vi.hoisted(() => ({ pathname: '/', unread: 0 }));

vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, ...rest }: { to: string; children?: ReactNode } & Record<string, unknown>) => {
    const { search: _search, activeProps: _a, ...props } = rest;
    return createElement('a', { href: to, ...props }, children);
  },
  useNavigate: () => () => {},
  // No static document is matched here: the shell draws its normal, app-running form (lib/static-document.ts).
  useMatches: ({ select }: { select?: (matches: unknown[]) => unknown } = {}) => (select ? select([]) : []),
  // The root loader sent no saved layout: the sidebar draws its default arrangement (components/shell/use-layout-prefs.ts).
  useLoaderData: ({ select }: { select?: (data: Record<string, unknown>) => unknown } = {}) => (select ? select({}) : {}),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({
      location: { pathname: state.pathname, href: state.pathname },
      resolvedLocation: { pathname: state.pathname, href: state.pathname },
    }),
}));
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_key: string, opts?: Record<string, unknown>) => {
      const text =
        (opts?.defaultValue as string | undefined) ??
        (opts?.defaultValue_other as string | undefined) ??
        _key;
      return text.replace('{{count}}', String(opts?.count ?? ''));
    },
  }),
}));
vi.mock('@/components/Providers', () => ({
  useSession: () => ({ data: null, isPending: false }),
  useResolvedUser: () => ({ resolved: null, refresh: () => {} }),
}));
vi.mock('@/hooks/useUnreadCount', () => ({ useUnreadCount: () => state.unread }));
vi.mock('@/hooks/useNotificationCount', () => ({ useNotificationCount: () => ({ count: 0 }) }));
vi.mock('@/hooks/useMediaQuery', () => ({ useMediaQuery: () => false }));

const { SiteShell } = await import('../SiteShell');
const { SECTIONS, SIDEBAR_SECTIONS, currentSection, isViewerPath, pageOwnsPrimary } = await import('../sections');
const { globeKeyAction } = await import('@/lib/planet/keys');
const { lay } = await import('@/lib/planet/globe/lay');

const ROOT = join(__dirname, '../../..');
const read = (p: string) => readFileSync(join(ROOT, p), 'utf8');

function html(pathname = '/', unread = 0): string {
  state.pathname = pathname;
  state.unread = unread;
  // The app renders the shell inside Providers' QueryClientProvider; the sidebar's risk-surface query (s14-16) needs
  // one, and with no session it never fetches.
  return renderToString(
    createElement(
      QueryClientProvider,
      { client: new QueryClient() },
      createElement(SiteShell, null, createElement('p', { id: 'page-content' }, 'The page')),
    ),
  );
}

describe('SiteShell renders complete without client hooks (B1, L1, L2)', () => {
  it('its own file calls no hook and imports no React state', () => {
    const src = read('components/shell/SiteShell.tsx');
    expect(src).not.toMatch(/\buse[A-Z]\w*\s*\(/);
    expect(src).not.toMatch(/from 'react'[^;]*\buse/);
    expect(src).not.toContain('useEffect');
  });

  it('renders the skip link, the sidebar, the content slot, the margin and the planet', () => {
    const out = html();
    expect(out.indexOf('class="site-skip"')).toBeGreaterThan(-1);
    // A5: the skip link is the first focusable element.
    expect(out.indexOf('class="site-skip"')).toBeLessThan(out.indexOf('site-sidebar'));
    expect(out).toContain('class="site-sidebar"');
    expect(out).toMatch(/<main id="main-content" tabindex="-1" class="site-main page-root">\s*<p id="page-content">The page<\/p>/);
    expect(out).toContain('class="site-margin"');
    expect(out).toContain('globe-nav__globe');
  });

  it('has the mark and the words RMH Studios as the link home, and a search field in the margin', () => {
    const out = html();
    // The mark is a decorative disc (the glyph is a mask in the ground's colour); the words are the link's text.
    expect(out).toMatch(
      /site-sidebar__brand"><a [^>]*href="\/"[^>]*><span class="lq-mark" aria-hidden="true"><\/span><span class="site-sidebar__brand-name">RMH Studios<\/span><\/a>/,
    );
    // The planet is ONE element for phone and desktop (GlobeNav).
    expect(out.match(/class="globe-nav"/g)).toHaveLength(1);
    expect(out).toMatch(/<form role="search" class="site-margin__search lq-capsule" action="\/explore" method="get"/);
    // The capsule: a glyph, a bare field (its ring is the capsule's) and the "/" key.
    const form = /<form role="search"[\s\S]*?<\/form>/.exec(out)![0];
    expect(form).toMatch(/<svg[^>]*aria-hidden="true"/);
    expect(form).toMatch(/<input[^>]*class="[^"]*lq-capsule__field field-bare/);
    expect(form).toMatch(/<kbd class="lq-kbd" aria-hidden="true">\/<\/kbd>/);
  });
});

describe('the sidebar never scrolls: its places are on the globe, however many (owner, 2026-11-12)', () => {
  const shell = read('components/shell/site-shell.css');
  const css = read('components/shell/globe-nav.css').replace(/\/\*[\s\S]*?\*\//g, '');
  const inner = /\n  \.site-sidebar__inner \{([^}]*)\}/.exec(shell)![1]!;
  const desktop = /\n@media \(min-width: 1024px\) \{[\s\S]*?\n  \.globe-nav \{([^}]*)\}/.exec(css)![1]!;

  // Where the margin is not displayed, search and the account sit in the brand row beside the mark, so they cost the
  // places no height (owner, 2026-12-08).
  it('is, top to bottom: the brand row with its tools, the words, the other places', () => {
    const out = html();
    const order = ['site-sidebar__brand', 'site-sidebar__tools', 'site-sidebar__sections', 'site-sidebar__more'].map((name) =>
      out.indexOf(name),
    );
    expect(order.every((at) => at > 0)).toBe(true);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
    expect(inner).not.toContain('overflow');
  });

  it('says in the document itself where each name stands on the globe, from its top to its foot', () => {
    const sidebar = /<aside class="site-sidebar">[\s\S]*?<\/aside>/.exec(html('/library'))![0];
    const rows = [...sidebar.matchAll(/<li ([^>]*)>/g)].map((m) => m[1]!);
    const at = rows.map((row) => Number(/--y:(-?[\d.]+)/.exec(row)![1]));
    expect(at.length).toBeGreaterThan(12);
    expect(at).toEqual([...at].sort((a, b) => a - b));
    expect(Math.min(...at)).toBeGreaterThan(-0.85);
    expect(Math.max(...at)).toBeLessThan(0.85);
    // The place on screen is the largest.
    const size = (row: string) => Number(/--s:([\d.]+)/.exec(row)![1]);
    const largest = rows.reduce((a, b) => (size(b) > size(a) ? b : a));
    expect(largest).toContain('data-place="/library"');
  });

  it('stands them on the globe the glass is drawn at, in the stylesheet', () => {
    const row = /\n\.site-sidebar__list > li \{([^}]*)\}/.exec(shell)![1]!;
    for (const name of ['--globe-r', '--globe-x', '--globe-y']) {
      expect(css, name).toContain(`${name}:`);
      expect(row, name).toContain(`var(${name})`);
      expect(/\n  \.globe-nav__planet \{([^}]*)\}/.exec(css)![1], name).toContain(`var(${name})`);
    }
    expect(row).toContain('translateY(calc(var(--y, 0) * var(--globe-r))) scale(var(--s, 1))');
  });

  it('shares its sticky box with the globe, so a page that rubber-bands carries both together', () => {
    for (const rule of ['position: sticky', 'inset-block-start: 16px', 'margin-block-start: 16px', 'block-size: calc(100dvh - 32px)']) {
      expect(inner, rule).toContain(rule);
      expect(desktop, rule).toContain(rule);
    }
    // The globe is under the names and takes no pointer.
    for (const rule of ['grid-column: 1', 'grid-row: 1', 'z-index: 0', 'pointer-events: none']) expect(desktop).toContain(rule);
    expect(inner).toContain('z-index: 1');
    expect(shell).toMatch(/\.site-sidebar \{\s*grid-column: 1;\s*grid-row: 1;/);
    expect(shell).toMatch(/\.site-main \{\s*grid-column: 2;\s*grid-row: 1;/);
    expect(shell).toMatch(/\.site-margin \{\s*grid-column: 3;\s*grid-row: 1;/);
    // It is a child of the frame (the grid), before the page: a page is sent while its lists are on their way
    // (web-rs `Page::early`), and what follows the lists would not be there yet.
    const out = html();
    expect(out.indexOf('class="site-margin"')).toBeGreaterThan(out.indexOf('site-shell__frame'));
    expect(out.indexOf('class="globe-nav"')).toBeGreaterThan(out.indexOf('site-shell__frame'));
    expect(out.indexOf('class="globe-nav"')).toBeLessThan(out.indexOf('id="main-content"'));
    expect(read('components/shell/SiteShell.tsx')).toMatch(/<GlobeNav \/>\s*<main [\s\S]*?<MarginColumn \/>\s*<\/div>/);
  });

  it('floats on a phone, and is a top layer only while the globe is out', () => {
    for (const layer of ['dock', 'sky']) {
      const rest = new RegExp(`\\n\\.globe-nav__${layer} \\{([^}]*)\\}`).exec(css)![1]!;
      expect(rest, layer).toContain('position: fixed');
      expect(rest, layer).toContain('z-index: var(--z-floating)');
    }
    expect(css).toMatch(/\[data-globe-wide\] \.globe-nav__sky \{[^}]*z-index: var\(--z-hub-orb-open\);/);
  });
});

describe('the sidebar lists the sections as words, and "You" is the account row (L4; owner, 2026-11-13)', () => {
  it('Feed, Inbox, Explore, Create, in that order: no "You", and Games leads the places below', () => {
    // "You" is still a section (`/sections` lists it, and a profile knows where it is); the sidebar does not name it.
    // Games is a section too, but the sidebar lists it first among the places (owner, 2026-12-02).
    expect(SECTIONS.map((s) => s.id)).toEqual(['front', 'inbox', 'explore', 'create', 'games', 'you']);
    expect(SIDEBAR_SECTIONS.map((s) => s.id)).toEqual(['front', 'inbox', 'explore', 'create']);
    const out = html();
    const nav = /<nav class="site-sidebar__sections" aria-label="Sections">([\s\S]*?)<\/nav>/.exec(out)![1]!;
    const labels = [...nav.matchAll(/<span class="site-sidebar__label">([^<]+)</g)].map((m) => m[1]);
    expect(labels).toEqual(['Feed', 'Inbox', 'Explore', 'Create']);
    // Nothing in the sidebar's lists is current on a profile: the account row is.
    expect(/<nav class="site-sidebar__sections"[\s\S]*?<\/nav>/.exec(html('/u/rmh'))![0]).not.toContain('aria-current');
  });

  it('signed out, the stem\'s tools are search and Sign in: "Everything" is the last tab of Explore', () => {
    const row = /<div class="site-sidebar__tools">([\s\S]*?)<\/div>/.exec(html())![1]!;
    expect(row).toMatch(/<a [^>]*href="\/explore"[^>]*aria-label="Search"/);
    expect(row).toMatch(/<a [^>]*href="\/login"[^>]*>Sign in<\/a>/);
    expect(row).not.toMatch(/href="\/sections"/);
  });

  it('knows the viewer\'s own pages from anyone else\'s', () => {
    expect(isViewerPath('/u/rmh', '/u/rmh')).toBe(true);
    expect(isViewerPath('/u/rmh/post/abc', '/u/rmh')).toBe(true);
    expect(isViewerPath('/u/rmhx', '/u/rmh')).toBe(false);
    expect(isViewerPath('/u/rmh', null)).toBe(false);
  });

  it('lists the other destinations as a second list, grouped by a hairline', () => {
    const out = html('/library');
    const nav = /<nav class="site-sidebar__more" aria-label="More places">([\s\S]*?)<\/nav>/.exec(out)![1]!;
    const hrefs = [...nav.matchAll(/<a [^>]*href="([^"]+)"/g)].map((m) => m[1]);
    for (const href of ['/games', '/library', '/communities', '/store', '/predictions']) expect(hrefs).toContain(href);
    // RMexcHange is a listing on /services, not a place (owner, 2026-12-15).
    expect(hrefs).not.toContain('/rmexchange');
    // Games leads the places (owner, 2026-12-02).
    expect(hrefs[0]).toBe('/games');
    // Nothing the four words already lead to, and nothing that needs an account or an admin when signed out.
    for (const href of ['/', '/explore', '/create', '/messages', '/admin']) expect(hrefs).not.toContain(href);
    expect(nav.match(/aria-current="page"/g)).toHaveLength(1);
    // One list, its groups (play, trade, build) opened by `data-break`.
    expect(nav.match(/<ul/g)).toHaveLength(1);
    expect(nav.match(/data-break/g)!.length).toBeGreaterThanOrEqual(1);
  });

  it('marks the current section and no other', () => {
    const out = html('/explore');
    const nav = /<nav class="site-sidebar__sections" aria-label="Sections">([\s\S]*?)<\/nav>/.exec(out)![1]!;
    expect(nav.match(/aria-current="page"/g)).toHaveLength(1);
    expect(/href="\/explore"[^>]*aria-current="page"/.test(nav)).toBe(true);
  });

  // The one top bar is the phone bar (`lq-bar`), hidden from 1024px where the sidebar carries the brand.
  it('is names alone, no sidebar button (it moved to the margin), and only the phone bar on top', () => {
    const out = html();
    const nav = /<nav class="site-sidebar__sections" aria-label="Sections">([\s\S]*?)<\/nav>/.exec(out)![1]!;
    expect(nav).not.toContain('<svg');
    expect(out).toContain('site-margin__actions');
    expect(out).not.toMatch(/<a [^>]*data-variant="\w+"[^>]*>Write a post/);
    expect(out.match(/<header/g) ?? []).toHaveLength(1);
    expect(out).toContain('<header class="lq-bar">');
  });

  it('knows which pages own the primary button (R4)', () => {
    expect(pageOwnsPrimary('/u/rmh/post/abc')).toBe(true);
    expect(pageOwnsPrimary('/u/rmh')).toBe(false);
    expect(pageOwnsPrimary('/news/some-headline-abc1234')).toBe(true);
    expect(pageOwnsPrimary('/news')).toBe(false);
    expect(pageOwnsPrimary('/news/stories/a-story')).toBe(false);
  });

  it('maps paths to sections', () => {
    expect(currentSection('/')).toBe('front');
    expect(currentSection('/explore')).toBe('explore');
    expect(currentSection('/games/altair')).toBe('games');
    expect(currentSection('/apps')).toBe('games');
    expect(currentSection('/messages')).toBe('inbox');
    expect(currentSection('/u/rmh')).toBe('you');
    expect(currentSection('/library')).toBeNull();
  });
});

describe('the globe (docs/design/navigation.md)', () => {
  it('opens by a button with aria-expanded and aria-controls naming the places, labelled Open navigation', () => {
    const out = html();
    const button = /<button[^>]*globe-nav__globe[^>]*>/.exec(out)![0];
    expect(button).toContain('aria-expanded="false"');
    expect(button).toContain('aria-label="Open navigation"');
    expect(button).toContain('data-close="Close navigation"');
    const controls = /aria-controls="([^"]+)"/.exec(button)![1];
    expect(out).toMatch(new RegExp(`<nav id="${controls}" class="globe-nav__pins" inert=""`));
    // Its states are the script's attributes, absent in the server's HTML.
    expect(out).not.toMatch(/data-open|data-live|data-globe(-out|-wide)?[=\s>]/);
  });

  it('is a link to /sections until the script is here, and without it (G7)', () => {
    expect(html()).toMatch(/<a class="globe-nav__fallback" href="\/sections">Open navigation<\/a>/);
    expect(read('components/shell/globe-nav.css')).toMatch(/\.globe-nav\[data-live\] \.globe-nav__fallback \{\s*display: none;/);
  });

  it('is all a phone has at the bottom: one globe, no bar of places beside it (owner, 2026-12-29)', () => {
    expect(html('/games/altair')).not.toContain('globe-nav__tab');
    expect(read('components/shell/globe-nav.css')).not.toContain('globe-nav__tab');
    expect(read('web-rs/crates/ui/src/shell/globe.rs')).not.toContain('globe-nav__tab');
  });

  it('carries every destination as a real link by its name, where it stands, and marks the current one', () => {
    const out = html('/games');
    const pins = /<nav id="[^"]+" class="globe-nav__pins"[^>]*>([\s\S]*?)<\/nav>/.exec(out)![1]!;
    const links = [...pins.matchAll(/<a [^>]*class="globe-nav__pin"[^>]*>/g)].map((m) => m[0]);
    // Signed out: no Inbox, no Admin.
    expect(links.length).toBeGreaterThanOrEqual(10);
    for (const href of ['/', '/explore', '/games', '/library', '/store']) {
      expect(links.some((l) => l.includes(`href="${href}"`)), href).toBe(true);
    }
    // RMexcHange left for the /services hub (owner, 2026-12-15).
    expect(links.some((l) => l.includes('href="/rmexchange"'))).toBe(false);
    const current = links.filter((l) => l.includes('aria-current="page"'));
    expect(current).toHaveLength(1);
    expect(current[0]).toContain('href="/games"');
    for (const link of links) expect(link).toMatch(/style="--y:-?[\d.]+;--s:[\d.]+"/);
    expect(pins.match(/globe-nav__pin-name/g)!.length).toBe(links.length);
    // The front page is named by the section word.
    expect(pins).toMatch(/globe-nav__pin-name">Feed</);
  });

  it('shows unread as a dot with a text equivalent at rest and a number on the Inbox pin (G8)', () => {
    const out = html('/', 3);
    expect(out).toMatch(/globe-nav__dot"><span class="sr-only">3 unread/);
    expect(html('/', 0)).not.toContain('globe-nav__dot');
  });

  it('names the sections either side as links a swipe follows, out of the tab order', () => {
    const peek = /<span class="globe-nav__peek" aria-hidden="true">([\s\S]*?)<\/span>/.exec(html('/explore'))![1]!;
    expect(peek).toMatch(/<a href="\/messages" data-side="prev" tabindex="-1">/i);
    expect(peek).toMatch(/<a href="\/create" data-side="next" tabindex="-1">/i);
  });

  it('keeps the script out of the page\'s own (it is fetched), and draws the glass on canvases of its own', () => {
    const src = read('components/shell/GlobeNav.tsx');
    expect(src).toMatch(/void import\('@\/lib\/planet\/planet'\)/);
    // Where the names stand is all the page itself has of it.
    expect(src.replace("from '@/lib/planet/globe/lay'", '')).not.toMatch(/from\s+['"]@\/lib\/planet/);
    expect(src).not.toMatch(/Worker|getContext|requestAnimationFrame|<canvas/);
    // The still globe is there without it: the canvas hides it, not the other way round.
    expect(read('components/shell/globe-nav.css')).toMatch(
      /\[data-globe\] \.globe-nav__planet,\n\[data-globe\] \.globe-nav__pins::before \{\s*visibility: hidden;/,
    );
  });
});

describe('the account\'s bar while the globe is out (G3a; owner, 2026-11-13)', () => {
  const css = read('components/shell/globe-nav.css').replace(/\/\*[\s\S]*?\*\//g, '');
  const bar = (out: string) => /<div class="globe-nav__bar"[^>]*>([\s\S]*?)<\/div>/.exec(out)!;

  it('signed out: Sign in, Search, Settings, each an icon with a short label', () => {
    const [whole, inner] = bar(html());
    expect(whole).toMatch(/^<div class="globe-nav__bar" role="group" aria-label="Account" inert=""/);
    const labels = [...inner!.matchAll(/globe-nav__bar-label">([^<]+)</g)].map((m) => m[1]);
    expect(labels).toEqual(['Sign in', 'Search', 'Settings']);
    expect(inner).toMatch(/<a [^>]*href="\/login"/);
    expect(inner).toMatch(/<a [^>]*href="\/settings"/);
    // The edition toggle and "All sections" left the bar (owner, 2026-11-13): Appearance and /sections keep them.
    expect(inner).not.toMatch(/href="\/sections"/);
    expect(inner).not.toContain('edition');
    // Every item leads with an icon that is decoration, and is a focus stop of the open globe.
    const items = [...inner!.matchAll(/<(?:a|button)[^>]*class="globe-nav__bar-item"[^>]*>/g)].map((m) => m[0]);
    expect(items).toHaveLength(3);
    for (const item of items) expect(item).toContain('data-globe-stop=""');
    expect(inner!.match(/<svg[^>]*aria-hidden="true"/g)).toHaveLength(3);
    // Search is a link to the page that searches, which the palette answers where script runs.
    expect(inner).toMatch(/<a [^>]*href="\/explore"[^>]*data-palette=""/);
    // Nothing in the menu writes a post (T7): the sidebar's button is the only one.
    expect(inner).not.toContain('Write a post');
  });

  it('comes after the pins, so it is after them in the tab order, and Tab stays inside all three', () => {
    const out = html();
    expect(out.indexOf('class="globe-nav__bar"')).toBeGreaterThan(out.indexOf('class="globe-nav__pins"'));
    expect(read('lib/planet/planet.ts')).toContain("'.globe-nav__pin, [data-globe-stop], [data-globe-button]'");
  });

  it('shows only while open, by opacity, and takes the pointer only then', () => {
    const rest = /\n\.globe-nav__bar \{([^}]*)\}/.exec(css)![1]!;
    expect(rest).toContain('opacity: 0');
    expect(rest).toContain('visibility: hidden');
    expect(css).toMatch(/\.globe-nav\[data-open\] \.globe-nav__bar \{\s*opacity: 1;\s*visibility: visible;/);
  });

  it('stands level with the way home, off the edge (iOS), with nothing under that', () => {
    const rest = /\n\.globe-nav__bar \{([^}]*)\}/.exec(css)![1]!;
    expect(rest).toContain('inset-block-end: calc(var(--globe-bottom) + var(--planet-moon) / 2 - 22px)');
    expect(rest).not.toContain('background');
    // The way home has the middle, and is over the bar.
    expect(rest).toContain('grid-template-columns: 1fr 48px 48px 72px 48px 48px 1fr');
    expect(css).toMatch(/\.globe-nav__bar-item:nth-child\(3\) \{\s*grid-column: 5;/);
    expect(rest).toContain('z-index: calc(var(--z-hub-orb-open) + 1)');
    expect(css).toMatch(/\[data-globe-out\] \.globe-nav__dock \{\s*z-index: calc\(var\(--z-hub-orb-open\) \+ 2\);/);
  });

  it('gives every item a 44px target', () => {
    const item = /\.globe-nav \.globe-nav__bar-item \{([^}]*)\}/.exec(css)![1]!;
    expect(item).toContain('inline-size: 48px');
    expect(item).toContain('block-size: 44px');
    // The words are names, not drawn: clipped at every size (owner, 2026-11-13).
    expect(css).toMatch(/\n\.globe-nav__bar-label \{[^}]*clip-path: inset\(50%\)/);
  });
});

describe('Escape closes and Tab stays inside while open (G4, G7)', () => {
  const base = { shiftKey: false, open: true, stops: 8, active: 3 };
  it('Escape closes an open globe and does nothing to a closed one', () => {
    expect(globeKeyAction({ ...base, key: 'Escape' })).toEqual({ type: 'close' });
    expect(globeKeyAction({ ...base, key: 'Escape', open: false })).toEqual({ type: 'none' });
  });
  it('Tab wraps at both ends and returns from outside', () => {
    expect(globeKeyAction({ ...base, key: 'Tab', active: 7 })).toEqual({ type: 'focus', index: 0 });
    expect(globeKeyAction({ ...base, key: 'Tab', shiftKey: true, active: 0 })).toEqual({ type: 'focus', index: 7 });
    expect(globeKeyAction({ ...base, key: 'Tab', active: -1 })).toEqual({ type: 'focus', index: 0 });
    expect(globeKeyAction({ ...base, key: 'Tab' })).toEqual({ type: 'none' });
  });
  it('ignores other keys', () => {
    expect(globeKeyAction({ ...base, key: 'a' })).toEqual({ type: 'none' });
  });
});

describe('the globe\'s stylesheet', () => {
  const css = read('components/shell/globe-nav.css').replace(/\/\*[\s\S]*?\*\//g, '');

  // Owner, 2026-12-29: "remove the background "flashes" as it opens and closes". Two dark layers on two clocks showed the
  // page's light ground between them. Nothing is laid over the page now: it fades, and its ground stays as it is.
  it('lays nothing over the page: what fades is the page', () => {
    expect(css).toMatch(/\[data-globe-out\] :is\(\.site-main, \.lq-bar[^{]*\{\s*opacity: 0;\s*pointer-events: none;/);
    expect(/\n\.globe-nav__veil \{([^}]*)\}/.exec(css)![1]).not.toContain('background');
    expect(css).not.toMatch(/--planet-night|--planet-dim/);
  });

  it('never transitions a layout property, blurs nothing, and does not move under Still', () => {
    const props = [...css.matchAll(/transition:\s*([^;]+);/g)]
      .filter((m) => m[1]!.trim() !== 'none')
      .flatMap((m) =>
        m[1]!
          .replace(/\([^()]*\)/g, '()')
          .split(',')
          .map((part) => part.trim().split(/\s+/)[0]),
      );
    expect(new Set(props)).toEqual(new Set(['opacity', 'visibility', 'translate', 'transform']));
    expect(css).not.toMatch(/backdrop-filter|[^-]filter:|blur\(/);
    expect(css).toMatch(/data-jelly-motion='still'[^{]*\{\s*transition: none;/);
  });

  it('writes no text under 12px', () => {
    for (const m of css.matchAll(/font-size: (\d+(?:\.\d+)?)px/g)) expect(Number(m[1])).toBeGreaterThanOrEqual(12);
  });

  it('tells the place on screen by its size and weight, not by a colour alone', () => {
    const shell = read('components/shell/site-shell.css');
    expect(shell).toMatch(/\.site-sidebar__link\[aria-current='page'\] \{\s*font-weight: 700;/);
    expect(css).toMatch(/\.globe-nav__pin\[aria-current='page'\] \{\s*font-weight: 700;/);
  });
});

// Review of Meniscus part 1 (2026-12-08): what the screenshots caught, pinned where a stylesheet can say it.
describe('the shell controls keep their shape, their ring and their floor (Meniscus review)', () => {
  const shell = read('components/shell/site-shell.css');
  it('draws the account as a circle: the doubled class outranks the base sheet\'s (0,1,1) control radius', () => {
    expect(shell).toMatch(/\.lq-me\.lq-me \{[^}]*border-radius: 50%;/);
    // The base rule it has to beat, so this fails if that rule ever gets heavier.
    expect(read('app/globals/loader-print-access.css')).toMatch(/:where\(\.vibe-app\)\s*:is\(\s*button,/);
  });

  it('rings the focused place round its word', () => {
    expect(shell).toMatch(/\.site-sidebar__link:focus-visible \{\s*outline: 2\.5px solid var\(--site-text\);/);
  });

  it('writes no text under 12px in the shell, and names the phone inbox by its content so the count is read', () => {
    for (const file of ['components/shell/site-shell.css', 'components/ui/liquid.css']) {
      for (const m of read(file).matchAll(/font-size: (\d+(?:\.\d+)?)px/g)) expect(Number(m[1]), file).toBeGreaterThanOrEqual(12);
    }
    const bar = read('components/shell/ShellBar.tsx');
    expect(bar).toMatch(/className="lq-act lq-bar__inbox" title=\{inboxLabel\}>/);
    expect(bar).toMatch(/<span className="sr-only">\{inboxLabel\}<\/span>/);
  });

  it('lifts the bottom-centre notices over a phone\'s globe, and sets the write button level with it', () => {
    expect(read('components/shell/globe-nav.css')).toContain('--globe-dish-clear: calc(14px + var(--planet-moon) + 16px);');
    expect(shell).toMatch(
      /--float-lift-hub: calc\(var\(--globe-dish-clear\) - var\(--site-floating-edge\)\);\s*--site-fab-row-bottom: 30px;/,
    );
  });

  // The rows are as many as the reader's places, on one globe. A finger that lands makes the one under it 44px and more.
  it('brings a name up to the finger that lands on it', () => {
    expect(read('lib/planet/planet.ts')).toMatch(/on<PointerEvent>\(aside, 'pointerdown'[\s\S]{0,80}'touch'\) point\(/);
    const items = Array.from({ length: 13 }, () => ({ room: 1, wide: 8 }));
    for (const { y } of lay(items, { here: 0, middle: false })) {
      const held = lay(items, { here: 0, hand: y, middle: false }).find((s) => Math.abs(s.y - y) <= s.high / 2)!;
      // On the shortest iPad: a globe of 300px.
      expect(held.high * 300).toBeGreaterThanOrEqual(44);
    }
  });
});
