/**
 * A URL per language (docs/translations.md): the prefix arithmetic, the allowlist, and the router rewrite both ways.
 *
 * What fails silently in production if it regresses: a prefix stripped from a page that has one URL is a duplicate page
 * (or an API handler reached under a second address), and a link that loses or doubles its prefix takes the reader out
 * of their language.
 */
import { createMemoryHistory, createRootRoute, createRoute, createRouter } from '@tanstack/react-router';
import { existsSync, readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { LOCALES, RTL_LOCALES } from '@/lib/i18n/config';
import {
  alternatesFor,
  localeRewrite,
  localeSwitchPath,
  localizedPageOf,
  localizedPaths,
  namespacesFor,
} from '@/lib/i18n/localized-paths';
import { stripUrlLocale, URL_LOCALES, urlLocaleOf, withUrlLocale } from '@/lib/i18n/url-locale';
import { SITE_URL } from '@/lib/seo';
import { catalogRoutes, STATIC_ROUTES } from '@/lib/sitemap';

describe('the prefix', () => {
  it('is one of a few shipped, left-to-right languages, and never English', () => {
    for (const locale of URL_LOCALES) {
      expect(LOCALES).toContain(locale);
      expect(locale).not.toBe('en');
      expect(RTL_LOCALES.has(locale), `${locale}: check the pages mirror before giving it URLs`).toBe(false);
    }
  });

  it('takes no address a route already has', () => {
    const top = readdirSync('app/routes').map((f) => f.split(/[./]/)[0]);
    const site = readdirSync('app/routes/_site').map((f) => f.split(/[./]/)[0]);
    for (const locale of URL_LOCALES) {
      expect([...top, ...site]).not.toContain(locale);
      expect(existsSync(`public/${locale}`)).toBe(false);
    }
  });

  it('is a whole, lower-case first segment', () => {
    expect(urlLocaleOf('/es')).toBe('es');
    expect(urlLocaleOf('/es/games')).toBe('es');
    for (const path of [
      '/',
      '/games',
      '/essays',
      '/es-MX/games',
      '/ES/games',
      '/de/games',
      '/ar',
      '/u/es',
      'es/games',
    ]) {
      expect(urlLocaleOf(path), path).toBeNull();
    }
  });

  it('comes off and goes on without loss', () => {
    for (const path of localizedPaths()) {
      for (const locale of URL_LOCALES) {
        const url = withUrlLocale(locale, path);
        expect(urlLocaleOf(url)).toBe(locale);
        expect(stripUrlLocale(url)).toBe(path);
      }
    }
    expect(withUrlLocale('es', '/')).toBe('/es');
    expect(stripUrlLocale('/games')).toBe('/games');
  });

  it('never strips to another site', () => {
    for (const path of ['/es//evil.example', '/es/\\evil.example', '/es/\\/evil.example', '/es///evil.example/x']) {
      expect(stripUrlLocale(path), path).toMatch(/^\/[^/\\]/);
    }
  });
});

describe('the pages with a URL per language', () => {
  it('are the audited kinds', () => {
    expect(localizedPageOf('/')).toBe('home');
    expect(localizedPageOf('/games')).toBe('games');
    expect(localizedPageOf('/games/altair')).toBe('game');
    expect(localizedPageOf('/library')).toBe('library');
    expect(localizedPageOf('/terms')).toBe('terms');
  });

  it('are nothing a member writes, nothing personal, nothing off the game list', () => {
    for (const path of [
      '/u/ana',
      '/p/123',
      '/wallet',
      '/settings',
      '/admin',
      '/api/games',
      '/_serverFn/abc',
      '/blog/post',
      '/news/story',
      '/library/some-book',
      '/security', // its body is not translated
      '/games/store',
      '/games/altair/updates',
      '/games/slice-it', // built from members' charts
      '/games/rmhmusic', // an app: noindex, canonical to the app itself
      '/games/no-such-game',
      '/games/__proto__',
      '/constructor',
      '/es/games', // takes unprefixed paths only
    ]) {
      expect(localizedPageOf(path), path).toBeNull();
      expect(alternatesFor(path), path).toEqual([]);
    }
  });

  it('are all in the sitemap', () => {
    const listed = new Set([...STATIC_ROUTES, ...catalogRoutes()].map((e) => e.loc));
    expect(localizedPaths().filter((p) => !listed.has(p))).toEqual([]);
  });

  it('render with the titles and descriptions loaded', () => {
    for (const path of localizedPaths()) expect(namespacesFor(localizedPageOf(path)!)).toContain('seo');
  });

  it('list every version of themselves, the same list from each', () => {
    for (const path of localizedPaths()) {
      const alternates = alternatesFor(path);
      expect(alternates.map((a) => a.hreflang)).toEqual(['en', ...URL_LOCALES, 'x-default']);
      const [english] = alternates;
      expect(english.href).toBe(SITE_URL + path);
      expect(alternates.at(-1)!.href).toBe(english.href);
      // Reciprocal: stripping any version's language gives the page whose list this is.
      for (const { hreflang, href } of alternates) {
        const pathname = href.slice(SITE_URL.length);
        expect(alternatesFor(stripUrlLocale(pathname))).toEqual(alternates);
        if (hreflang !== 'x-default') expect(urlLocaleOf(pathname) ?? 'en').toBe(hreflang);
      }
    }
  });
});

describe('the router rewrite', () => {
  const at = async (path: string) => {
    const root = createRootRoute();
    const paths = ['/', '/games', '/games/$gameId', '/wallet', '/api/$'] as const;
    const routes = paths.map((p) => createRoute({ getParentRoute: () => root, path: p, component: () => null }));
    const router = createRouter({
      routeTree: root.addChildren(routes),
      history: createMemoryHistory({ initialEntries: [path] }),
      rewrite: localeRewrite('es'),
    });
    await router.load();
    return router;
  };
  const matched = (router: Awaited<ReturnType<typeof at>>) => router.state.matches.at(-1)?.routeId;

  it('matches a prefixed page as the page itself', async () => {
    for (const [url, route, path] of [
      ['/es', '/', '/'],
      ['/es/games', '/games', '/games'],
      ['/es/games/altair', '/games/$gameId', '/games/altair'],
      ['/es/games?kind=app', '/games', '/games'],
    ]) {
      const router = await at(url);
      expect(matched(router), url).toBe(route);
      expect(router.state.location.pathname).toBe(path);
      expect(router.state.location.publicHref).toBe(url);
    }
  });

  it('matches nothing for a prefixed address that is not a page with one', async () => {
    for (const url of ['/es/wallet', '/es/api/me', '/es/games/no-such-game', '/fr/games', '/es/es/games']) {
      const router = await at(url);
      expect(matched(router), url).toBe('__root__');
      // Still prefixed, so the root route's guard sees it and redirects.
      expect(router.state.location.pathname, url).toBe(url);
    }
  });

  it('writes links in the language where the page has it, and plain where it does not', async () => {
    const router = await at('/es/games');
    const href = (to: string, params?: Record<string, string>) =>
      router.buildLocation({ to, params } as never).publicHref;
    expect(href('/')).toBe('/es');
    expect(href('/games')).toBe('/es/games');
    expect(href('/games/$gameId', { gameId: 'altair' })).toBe('/es/games/altair');
    expect(href('/games/$gameId', { gameId: 'slice-it' })).toBe('/games/slice-it');
    expect(href('/wallet')).toBe('/wallet');
  });

  it('keeps the query and the fragment', async () => {
    const router = await at('/es/games');
    expect(router.buildLocation({ to: '/games', search: { kind: 'app' }, hash: 'apps' } as never).publicHref).toBe(
      '/es/games?kind=app#apps',
    );
  });
});

describe('choosing a language', () => {
  it('goes to the page in that language', () => {
    expect(localeSwitchPath('es', '/games', null)).toBe('/es/games');
    expect(localeSwitchPath('fr', '/es/games', 'es')).toBe('/fr/games');
    expect(localeSwitchPath('en', '/es/games', 'es')).toBe('/games');
    expect(localeSwitchPath('es', '/', null)).toBe('/es');
    expect(localeSwitchPath('en', '/es', 'es')).toBe('/');
  });

  it('goes to the plain address for a language without URLs, where the cookie decides', () => {
    expect(localeSwitchPath('ja', '/es/games', 'es')).toBe('/games');
  });

  it('switches in place where the page has one URL', () => {
    expect(localeSwitchPath('es', '/settings', null)).toBeNull();
    expect(localeSwitchPath('ja', '/games', null)).toBeNull();
    expect(localeSwitchPath('es', '/es/games', 'es')).toBeNull();
  });

  it('reloads a page with one URL that a prefixed document has moved to', () => {
    expect(localeSwitchPath('en', '/u/ana', 'es')).toBe('/u/ana');
    expect(localeSwitchPath('es', '/u/ana', 'es')).toBeNull();
  });
});
