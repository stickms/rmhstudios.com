/**
 * The site shell (Steel section 9, 8.1; plan 15.1): it renders complete with no client hooks of its own, the sidebar
 * lists the sections as words ("You" is its account row), and the phone globe is a button that exposes `aria-expanded`, opens on a state
 * attribute and closes on Escape. The suite is `node` (no DOM), so markup is asserted through `renderToString`, the
 * keyboard rules through the pure functions the component delegates to, and the motion contract through the stylesheet.
 * `testing/e2e/site-rest.mjs` drives the real thing in a browser.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createElement, type ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { describe, expect, it, vi } from 'vitest';
import { placePoints } from '@/lib/globe/points';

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
const { globeKeyAction } = await import('../globe-nav-state');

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

  it('renders the skip link, the sidebar, the content slot, the margin and the docked globe', () => {
    const out = html();
    expect(out.indexOf('class="site-skip"')).toBeGreaterThan(-1);
    // A5: the skip link is the first focusable element.
    expect(out.indexOf('class="site-skip"')).toBeLessThan(out.indexOf('site-sidebar'));
    expect(out).toContain('class="site-sidebar"');
    expect(out).toMatch(/<main id="main-content" tabindex="-1" class="site-main page-root">\s*<p id="page-content">The page<\/p>/);
    expect(out).toContain('class="site-margin"');
    expect(out).toContain('globe-nav__globe');
    expect(out).toContain('data-chrome="ball"');
  });

  it('has the mark and the words RMH Studios as the link home, room for the globe in the sidebar, and a search field in the margin', () => {
    const out = html();
    // The mark is a decorative disc (the glyph is a mask in the ground's colour); the words are the link's text.
    expect(out).toMatch(
      /site-sidebar__brand"><a [^>]*href="\/"[^>]*><span class="lq-mark" aria-hidden="true"><\/span><span class="site-sidebar__brand-name">RMH Studios<\/span><\/a>/,
    );
    // The globe is ONE element for phone and desktop (GlobeNav); the sidebar only keeps its place.
    expect(out).toContain('site-sidebar__globe-space');
    expect(out.match(/data-chrome="ball"/g)).toHaveLength(1);
    expect(out).toMatch(/<form role="search" class="site-margin__search lq-capsule" action="\/explore" method="get"/);
    // The capsule: a glyph, a bare field (its ring is the capsule's) and the "/" key.
    const form = /<form role="search"[\s\S]*?<\/form>/.exec(out)![0];
    expect(form).toMatch(/<svg[^>]*aria-hidden="true"/);
    expect(form).toMatch(/<input[^>]*class="[^"]*lq-capsule__field field-bare/);
    expect(form).toMatch(/<kbd class="lq-kbd" aria-hidden="true">\/<\/kbd>/);
  });
});

describe('the sidebar never scrolls: the lists give way to the globe and the foot (owner, 2026-11-12)', () => {
  const shell = read('components/shell/site-shell.css');
  // Meniscus (owner, 2026-12-08; review of part 1): the account no longer takes a row above the bulb, where it pushed
  // the last places out between 1024 and 1279. Where the margin is not displayed, search and the account sit in the
  // brand row at the stem's top, beside the mark, so they cost the places no height.
  it('is, top to bottom: the brand row with its tools, the words, the other places, the bulb', () => {
    const out = html();
    expect(out).not.toContain('site-sidebar__account');
    const order = ['site-sidebar__brand', 'site-sidebar__tools', 'site-sidebar__sections', 'site-sidebar__more', 'site-sidebar__globe-space'].map(
      (name) => out.indexOf(name),
    );
    expect(order.every((at) => at > 0)).toBe(true);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
  });

  it('clips, never scrolls, and drops whole links when the window is short', () => {
    const inner = /\.site-sidebar__inner \{([^}]*)\}/.exec(shell)![1]!;
    expect(inner).not.toContain('overflow');
    expect(shell).toMatch(/\.site-sidebar__sections,\s*\.site-sidebar__more \{\s*min-block-size: 0;\s*overflow: hidden;/);
    // The second list takes what is left and the five words shrink only after it; the globe's place never shrinks.
    expect(shell).toMatch(/\.site-sidebar__more \{\s*flex: 1 1 0;/);
    expect(shell).toMatch(/\.site-sidebar__sections \{\s*flex: 0 1 auto;/);
    // The bulb is as tall as the stem is wide, so its round foot is concentric with the globe.
    expect(shell).toMatch(/\.site-sidebar__globe-space \{[^}]*flex: none;\s*block-size: var\(--shell-nav, 208px\);/);
    expect(shell).toMatch(/flex-flow: column wrap;/);
  });

  it('centres the globe in the bulb: 16px of frame plus the bulb\'s radius less the globe\'s', () => {
    const css = read('components/shell/globe-nav.css');
    const desktop = /@media \(min-width: 1024px\) \{\s*\.globe-nav \{([^}]*)\}/.exec(css)![1]!;
    // 16 + (208 - 124) / 2 = 58: the ball's centre is the bulb's centre.
    expect(desktop).toContain('--globe-bottom: 58px');
    expect(shell).not.toContain('site-sidebar__write');
  });

  it('keeps the bulb a whole circle on a short window: it rises behind the last places instead of being cut', () => {
    const short = /@media \(min-width: 1024px\) and \(max-height: 884px\), \(min-width: 1280px\) and \(max-height: 908px\) \{([\s\S]*?)\n\}\n/.exec(shell)![1]!;
    expect(short).toMatch(/\.site-sidebar__globe-space \{\s*margin-block-start: calc\(76px - var\(--shell-nav, 208px\) \/ 2\);/);
    expect(short).not.toMatch(/globe-space \{[^}]*block-size/);
    // Under the stem's contents and never taking their clicks.
    expect(shell).toMatch(/\.site-sidebar__globe-space \{[^}]*z-index: -1;[^}]*pointer-events: none;/);
  });
});

describe('on desktop the docked globe is part of the sidebar, not a fixed layer (owner, 2026-11-13)', () => {
  const shell = read('components/shell/site-shell.css');
  const css = read('components/shell/globe-nav.css').replace(/\/\*[\s\S]*?\*\//g, '');
  const desktop = /@media \(min-width: 1024px\) \{\s*\.globe-nav \{([^}]*)\}/.exec(css)![1]!;

  it('has the sidebar\'s own sticky geometry, so a page that rubber-bands carries both together', () => {
    const inner = /\.site-sidebar__inner \{([^}]*)\}/.exec(shell)![1]!;
    for (const rule of ['position: sticky', 'inset-block-start: 16px', 'margin-block-start: 16px', 'block-size: calc(100dvh - 32px)']) {
      expect(inner, rule).toContain(rule);
      expect(desktop, rule).toContain(rule);
    }
    // The dock and the pin anchor are placed inside that box; nothing of the docked globe is fixed.
    const dock = /@media \(min-width: 1024px\) \{[\s\S]*?\.globe-nav \.globe-nav__dock \{([^}]*)\}/.exec(css)![1]!;
    expect(dock).toContain('position: absolute');
    expect(dock).toContain('inset-block-end: calc(var(--globe-bottom) - 16px)');
    const pins = /@media \(min-width: 1024px\) \{[\s\S]*?\.globe-nav \.globe-nav__pins \{([^}]*)\}/.exec(css)![1]!;
    expect(pins).toContain('position: absolute');
    expect(pins).toContain('inset-block-end: calc(var(--globe-bottom) - 16px + var(--globe-d) / 2)');
  });

  it('lies over the sidebar\'s cell without taking its pointer, and the columns are placed by name', () => {
    expect(desktop).toContain('grid-column: 1');
    expect(desktop).toContain('grid-row: 1');
    expect(desktop).toContain('pointer-events: none');
    expect(css).toMatch(/\.globe-nav \.globe-nav__dock \{[^}]*pointer-events: auto;/);
    expect(shell).toMatch(/\.site-sidebar \{\s*grid-column: 1;\s*grid-row: 1;/);
    expect(shell).toMatch(/\.site-main \{\s*grid-column: 2;\s*grid-row: 1;/);
    expect(shell).toMatch(/\.site-margin \{\s*grid-column: 3;\s*grid-row: 1;/);
    // The globe is a child of the frame (the grid), after the columns, so the tab order is unchanged.
    const out = html();
    const frame = out.indexOf('site-shell__frame');
    expect(out.indexOf('class="site-margin"')).toBeGreaterThan(frame);
    expect(out.indexOf('class="globe-nav"')).toBeGreaterThan(out.indexOf('class="site-margin"'));
    expect(read('components/shell/SiteShell.tsx')).toMatch(/<MarginColumn \/>[\s\S]*?<GlobeNav \/>\s*<\/div>/);
  });

  it('stays a fixed ball on a phone, 18px above the bottom edge', () => {
    expect(css).toMatch(/\n\.globe-nav__dock \{\s*position: fixed;/);
    // Docked it is the floating layer; only the open globe is a top layer.
    expect(css).toMatch(/\n\.globe-nav__dock \{[^}]*z-index: var\(--z-floating\);/);
    expect(css).toMatch(/\.globe-nav\[data-open\] \.globe-nav__dock \{\s*z-index: var\(--z-hub-orb-open\);/);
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

  // Meniscus (owner, 2026-12-08): each row has a line icon (decorative, so aria-hidden), and the one top bar is the
  // phone bar (`lq-bar`), hidden from 1024px where the stem carries the brand.
  it('gives each row a hidden line icon, no sidebar button (it moved to the margin), and only the phone bar on top', () => {
    const out = html();
    const nav = /<nav class="site-sidebar__sections" aria-label="Sections">([\s\S]*?)<\/nav>/.exec(out)![1]!;
    expect(nav.match(/<svg/g)).toHaveLength(4);
    expect(nav.match(/<svg[^>]*aria-hidden="true"/g)).toHaveLength(4);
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

describe('the phone globe (G1 to G8)', () => {
  it('is a button with aria-expanded and aria-controls naming the pins nav, labelled Open navigation', () => {
    const out = html();
    const button = /<button[^>]*globe-nav__globe[^>]*>/.exec(out)![0];
    expect(button).toContain('aria-expanded="false"');
    expect(button).toContain('aria-label="Open navigation"');
    expect(button).toContain('data-chrome="ball"');
    // The canvas is sized for the open globe only while it is open (lib/globe/view.ts sets data-chrome-max then).
    expect(button).not.toContain('data-chrome-max');
    const controls = /aria-controls="([^"]+)"/.exec(button)![1];
    expect(out).toContain(`<nav id="${controls}" class="globe-nav__pins"`);
    // State is one attribute, absent at rest.
    expect(out).not.toMatch(/class="globe-nav"[^>]*data-open/);
  });

  it('is a link to /sections with scripting off (G7)', () => {
    expect(html()).toMatch(/<noscript><a class="globe-nav__fallback" href="\/sections">Open navigation<\/a><\/noscript>/);
  });

  it('carries every destination as a real link with an icon and a name, and marks the current one', () => {
    const out = html('/games');
    const pins = /<nav id="[^"]+" class="globe-nav__pins"[^>]*>([\s\S]*?)<\/nav>/.exec(out)![1]!;
    const links = [...pins.matchAll(/<a [^>]*class="globe-nav__pin"[^>]*>/g)].map((m) => m[0]);
    // Every destination the liquid globe carried (lib/sidebar-nav), not five words. Signed out: no Inbox, no Admin.
    expect(links.length).toBeGreaterThanOrEqual(10);
    for (const href of ['/', '/explore', '/games', '/library', '/store']) {
      expect(links.some((l) => l.includes(`href="${href}"`)), href).toBe(true);
    }
    // RMexcHange left the globe for the /services hub (owner, 2026-12-15).
    expect(links.some((l) => l.includes('href="/rmexchange"'))).toBe(false);
    const current = links.filter((l) => l.includes('aria-current="page"'));
    expect(current).toHaveLength(1);
    expect(current[0]).toContain('href="/games"');
    expect(current[0]).toContain('data-pin="current"');
    expect(pins.match(/globe-nav__pin-dot/g)!.length).toBe(links.length);
    expect(pins.match(/globe-nav__pin-name/g)!.length).toBe(links.length);
    // The front page is named by the section word.
    expect(pins).toMatch(/globe-nav__pin-name">Feed</);
    // The two text links that hung under the globe are gone: the menu does not write a post (owner, 2026-11-13).
    expect(pins).not.toContain('Write a post');
    expect(pins).not.toContain('All sections');
  });

  it('shows unread as a dot with a text equivalent when docked and a number on the Inbox pin (G8)', () => {
    const out = html('/', 3);
    expect(out).toMatch(/globe-nav__dot"><span class="sr-only">3 unread/);
    expect(html('/', 0)).not.toContain('globe-nav__dot');
  });

  it('reaches the chrome renderer only through a dynamic import (V4)', () => {
    const src = read('components/shell/GlobeNav.tsx');
    expect(src).toMatch(/void import\('@\/lib\/chrome'\)\.then\(\(m\) => m\.animateChrome\(360\)\)/);
    expect(src).not.toMatch(/from\s+['"]@\/lib\/chrome/);
    expect(src).not.toMatch(/Worker|getContext|requestAnimationFrame|<canvas/);
  });
});

describe('the bar under the open globe (G3a; owner, 2026-11-13)', () => {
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
    // Nothing in the menu writes a post (T7): the sidebar's button is the only one.
    expect(inner).not.toContain('Write a post');
  });

  it('comes after the pins, so it is after them in the tab order, and Tab stays inside all three', () => {
    const out = html();
    expect(out.indexOf('class="globe-nav__bar"')).toBeGreaterThan(out.indexOf('class="globe-nav__pins"'));
    expect(read('components/shell/GlobeNav.tsx')).toContain("'[data-pin], [data-globe-stop], [data-globe-button]'");
  });

  it('shows only while open, by opacity, and only its items take the pointer', () => {
    const rest = /\n\.globe-nav__bar \{([^}]*)\}/.exec(css)![1]!;
    expect(rest).toContain('opacity: 0');
    expect(rest).toContain('visibility: hidden');
    expect(rest).toContain('pointer-events: none');
    expect(rest).toMatch(/transition:\s*opacity 0\.18s ease,\s*visibility 0s linear 0\.18s;/);
    expect(css).toMatch(/\.globe-nav\[data-open\] \.globe-nav__bar \{\s*opacity: 1;\s*visibility: visible;/);
    expect(css).toMatch(/\.globe-nav\[data-open\] \.globe-nav__bar-item \{\s*pointer-events: auto;/);
  });

  it('floats above the safe area by the docked globe\'s inset rule, never flush to the edge (iOS)', () => {
    const rest = /\n\.globe-nav__bar \{([^}]*)\}/.exec(css)![1]!;
    expect(rest).toContain('inset-block-end: calc(18px + env(safe-area-inset-bottom, 0px) + var(--vv-follow, 0px))');
    expect(rest).not.toMatch(/inset-inline: 0|inline-size: 100/);
    expect(rest).toContain('z-index: calc(var(--z-hub-orb-open) + 1)');
  });

  it('gives every item a 44px target, and stands as a column of icons when the window is too short', () => {
    const item = /\.globe-nav \.globe-nav__bar-item \{([^}]*)\}/.exec(css)![1]!;
    expect(item).toContain('min-inline-size: 44px');
    expect(item).toContain('min-block-size: 44px');
    // The words are names, not drawn: clipped at every size (owner, 2026-11-13).
    expect(css).toMatch(/\n\.globe-nav__bar-label \{[^}]*clip-path: inset\(50%\)/);
    const short = /@media \(max-height: 480px\), \(min-width: 1024px\) and \(max-height: 660px\) \{([\s\S]*?)\n\}\n/.exec(css)![1]!;
    expect(short).toContain('flex-direction: column');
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

describe('the globe animates transform and opacity only, in 360 ms (G2, G6)', () => {
  const css = read('components/shell/globe-nav.css').replace(/\/\*[\s\S]*?\*\//g, '');

  it('opens by transform (4.5x on a phone) in 0.36s on cubic-bezier(0.2, 0, 0, 1), under a flat 80% veil', () => {
    // 360 ms at rest; a quick reader's tempo shortens it (lib/tempo.ts) and a released pull sets the rest (`--globe-dur`).
    expect(css).toMatch(/transition: transform var\(--globe-dur, calc\(0\.36s \* var\(--tempo, 1\)\)\) var\(--globe-ease\)/);
    expect(css).toContain('--globe-ease: var(--m4-curve)');
    expect(read('app/styles/steel-chrome.css')).toContain('--m4-curve: cubic-bezier(0.2, 0, 0, 1)');
    expect(css).toMatch(/scale\(var\(--globe-scale, 4\.5\)\)/);
    expect(css).toMatch(/\.globe-nav\[data-open\] \.globe-nav__veil \{[^}]*opacity: 0\.8/);
    expect(css).not.toMatch(/backdrop-filter|[^-]filter:|blur\(/);
  });

  it('brings the drawn body in as a crossfade over the first paint, 360 ms in all', () => {
    // The first paint is its own element under the canvas, so it can outlast the swap.
    expect(html()).toMatch(/<button[^>]*globe-nav__globe[^>]*><span class="globe-nav__first" aria-hidden="true"><svg/);
    // It draws one dot per destination on the near side, where the body's first frame has them (identity pose).
    const first = /<span class="globe-nav__first[\s\S]*?<\/svg>/.exec(html())![0];
    const count = (html().match(/class="globe-nav__pin"/g) ?? []).length;
    expect(count).toBeGreaterThan(4);
    const near = placePoints(count).filter((p) => p.bz > 0.05);
    expect(first.match(/<circle class="globe-nav__first-pin"/g)).toHaveLength(near.length);
    // Orbit (2026-12-14) replaced the chrome ball's white dots: a destination is an accent dot in a collar of the
    // body's colour, in the first paint and in the body, and the first paint types no colour (tokens, globe-nav.css).
    expect(first).not.toMatch(/#[0-9a-f]{3,6}"/i);
    expect(css).toMatch(/\.globe-nav__first-pin \{[^}]*fill: var\(--site-accent\);/);
    expect(read('lib/globe/shader.ts')).toContain('col = mix(col, u_pal[4], pin * smoothstep(pa + aa, pa - aa, dd));');
    expect(first).toContain(`cx="${(near[0]!.bx * 50).toFixed(2)}" cy="${(near[0]!.by * 50).toFixed(2)}"`);
    // The canvas is transparent until the body's first frame, then fades in over 280 ms.
    expect(css).toMatch(/\.globe-nav \.globe-nav__globe > canvas \{\s*opacity: 0;\s*transition: opacity 0\.28s ease;/);
    expect(css).toMatch(/\.globe-nav__globe\[data-chrome-live\] > canvas \{\s*opacity: 1;/);
    // The first paint leaves only after the body is opaque: an 80 ms fade delayed by those 280 ms.
    expect(css).toMatch(/\.globe-nav \.globe-nav__first \{[^}]*transition: opacity 0\.08s linear 0\.28s;/);
    expect(css).toMatch(/\.globe-nav__globe\[data-chrome-live\] \.globe-nav__first \{\s*opacity: 0;/);
    // Nothing is switched off in one frame any more.
    expect(css).not.toMatch(/data-chrome-live\][^{]*\{[^}]*(display: none|background: none)/);
  });

  it('never transitions a layout property', () => {
    const props = [...css.matchAll(/transition:\s*([^;]+);/g)]
      .filter((m) => m[1]!.trim() !== 'none')
      .flatMap((m) =>
        // Commas inside a calc() or var() are not list separators.
        m[1]!
          .replace(/\([^()]*(\([^()]*(\([^()]*\))?[^()]*\))?[^()]*\)/g, '()')
          .split(',')
          .map((part) => part.trim().split(/\s+/)[0]),
      );
    // `background-color` is the hover fill on the bar's items (M1, 90 ms) and `color` a pin's hover ink (M1): colours,
    // not moves. A pin's opacity is written per frame by the globe and is never transitioned.
    expect(new Set(props)).toEqual(new Set(['transform', 'opacity', 'visibility', 'background-color', 'color']));
  });

  it('floats 18px above the bottom edge and follows Safari\'s toolbar and the inset in CSS', () => {
    expect(css).toMatch(/--globe-bottom: calc\(18px \+ env\(safe-area-inset-bottom, 0px\) \+ var\(--vv-follow, 0px\)\)/);
    expect(css).toMatch(/\.globe-nav__dock \{[^}]*inset-block-end: var\(--globe-bottom\)/);
  });

  it('places pins by transform from the sphere, never from fixed offsets, and hangs no link under the globe', () => {
    expect(css).not.toMatch(/data-slot-pos/);
    expect(css).not.toMatch(/globe-nav__write|globe-nav__more/);
    // The pins wait for the body AND for the menu: docked, the destinations are the dots the body draws on the sphere.
    expect(css).toMatch(/\.globe-nav\[data-open\]\[data-globe-live\] \.globe-nav__pins \{\s*opacity: 1;/);
    expect(css).not.toMatch(/\.globe-nav\[data-globe-live\] \.globe-nav__pins \{/);
    expect(read('lib/globe/view.ts')).toContain('ball.dots[1] = DOTS.docked[1] + (DOTS.open[1] - DOTS.docked[1]) * k;');
  });

  it('keeps the pin anchor on the ball docked, scaled with it, so the icons arrive in place; they take no pointer until open', () => {
    const pins = /\n\.globe-nav__pins \{([^}]*)\}/.exec(css)![1]!;
    expect(pins).toContain('inset-block-end: calc(var(--globe-bottom) + var(--globe-d) / 2)');
    expect(pins).toContain('transform: scale(calc(1 / var(--globe-scale, 4.5)))');
    expect(pins).toContain('pointer-events: none');
    expect(css).toMatch(/\.globe-nav\[data-open\]\[data-globe-live\] \.globe-nav__pins \{[^}]*pointer-events: auto;/);
    // Docked the pins are not shown: the nav is inert until the menu opens.
    expect(html()).toMatch(/class="globe-nav__pins"[^>]* inert/);
  });

  it('is the navigator on desktop too: a 124px ball at the foot of the sidebar that grows to 440px', () => {
    const desktop = /@media \(min-width: 1024px\) \{\s*\.globe-nav \{([^}]*)\}/.exec(css)![1]!;
    expect(desktop).toContain('--globe-d: 124px');
    expect(desktop).toContain('--globe-open-d: 440px');
    expect(desktop).not.toContain('display: none');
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

  it('keeps a stem row\'s focus ring inside the clipping list', () => {
    expect(shell).toMatch(/\.site-sidebar__link:focus-visible \{\s*outline-offset: -2px;/);
  });

  it('writes no text under 12px in the shell, and names the phone inbox by its content so the count is read', () => {
    for (const file of ['components/shell/site-shell.css', 'components/ui/liquid.css']) {
      for (const m of read(file).matchAll(/font-size: (\d+(?:\.\d+)?)px/g)) expect(Number(m[1]), file).toBeGreaterThanOrEqual(12);
    }
    const bar = read('components/shell/ShellBar.tsx');
    expect(bar).toMatch(/className="lq-act lq-bar__inbox" title=\{inboxLabel\}>/);
    expect(bar).toMatch(/<span className="sr-only">\{inboxLabel\}<\/span>/);
  });

  it('lifts the bottom-centre notices over the phone globe\'s dish, not the old bare ball', () => {
    expect(read('components/shell/globe-nav.css')).toMatch(/--globe-dish-clear: calc\(18px \+ 64px \+ 12px \+ 28px\);/);
    expect(shell).toMatch(
      /@media \(max-width: 1023\.98px\) \{\s*\.site-shell:has\(\[data-floating='hub'\]\) \{\s*--float-lift-hub: calc\(var\(--globe-dish-clear, 122px\) - var\(--site-floating-edge\)\);/,
    );
  });

  it('gives stem rows 44px under a coarse pointer (the 38px fine-pointer rows are design.md section 1\'s exception)', () => {
    expect(shell).toMatch(/\.site-sidebar__link \{[^}]*block-size: var\(--stem-row, 38px\);/);
    expect(shell).toMatch(/@media \(min-width: 1024px\) and \(pointer: coarse\) \{\s*\.site-sidebar__inner \{\s*--stem-row: 44px;/);
  });
});
