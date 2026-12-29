/**
 * Which pages have a URL per language, and nothing else does (docs/translations.md).
 *
 * The list is an audit, not a convenience: each entry promises that the page is public, indexable, the same for every
 * signed-out reader, and that what it shows is the site's own text, which `t()` translates. A page made of what members
 * write (a post, a profile, a community) is in whatever language they wrote it in, so a Spanish URL for it would be a
 * duplicate of the English one. Those pages keep one URL and stay out of hreflang.
 *
 * A prefixed URL for anything not listed redirects to the page's own URL (app/routes/__root.tsx).
 */
import { games } from '@/lib/catalog';
import type { Locale, Namespace } from '@/lib/i18n/config';
import { stripUrlLocale, URL_LOCALES, urlLocaleOf, type UrlLocale, withUrlLocale } from '@/lib/i18n/url-locale';
import { SITE_URL } from '@/lib/seo';

/**
 * The kinds of page with localized URLs. Each has its own title, description and namespaces.
 *
 * `/security` is not one: its body is English in the component (components/security/SecurityPage.tsx), not `t()` strings.
 */
export type LocalizedPage = 'home' | 'games' | 'game' | 'library' | 'privacy' | 'terms' | 'cookies' | 'copyright';

const STATIC_PAGES: Readonly<Record<string, LocalizedPage>> = {
  '/': 'home',
  '/games': 'games',
  '/library': 'library',
  '/privacy': 'privacy',
  '/terms': 'terms',
  '/cookies': 'cookies',
  '/copyright': 'copyright',
};

/**
 * The titles whose page (`/games/$gameId`) is the site's: listed, and played here. An app's page is `noindex` and
 * canonical to the app, an off-site or unlisted title is not in the sitemap, and `slice-it` has a page of its own built
 * from members' charts (app/routes/games/_library/slice-it.tsx).
 */
const GAME_IDS: ReadonlySet<string> = new Set(
  games.filter((g) => g.href.startsWith('/') && !g.unlisted && g.id !== 'slice-it').map((g) => g.id),
);

const GAME_PATH = /^\/games\/([^/]+)$/;

/** What kind of localized page an UNPREFIXED pathname is, or null when the page has one URL only. */
export function localizedPageOf(pathname: string): LocalizedPage | null {
  if (Object.hasOwn(STATIC_PAGES, pathname)) return STATIC_PAGES[pathname];
  const id = GAME_PATH.exec(pathname)?.[1];
  return id !== undefined && GAME_IDS.has(id) ? 'game' : null;
}

/** Every unprefixed pathname with a URL per language. */
export function localizedPaths(): string[] {
  return [...Object.keys(STATIC_PAGES), ...[...GAME_IDS].map((id) => `/games/${id}`)];
}

/**
 * The namespaces each kind of page draws in its server render, beyond `CORE_NAMESPACES`. A prefixed page is rendered with
 * them loaded, because its text is the reason the URL exists; at an unprefixed URL they still load in the browser, as they
 * always did.
 */
const LEGAL = ['c-lockdown', 'f-access'] as const satisfies readonly Namespace[];
const GAMES = ['games-hub', 'game-access', 'game-updates', 'f-arcade'] as const satisfies readonly Namespace[];
const PAGE_NAMESPACES: Readonly<Record<LocalizedPage, readonly Namespace[]>> = {
  home: ['f-feed-plus'],
  games: GAMES,
  game: GAMES,
  library: [],
  privacy: LEGAL,
  terms: LEGAL,
  cookies: LEGAL,
  copyright: LEGAL,
};

/** Drawn by the shell on every page. `seo` is the titles and descriptions (components/i18n/localized-head.ts). */
const SHELL_NAMESPACES = ['seo', 'c-ui', 'feed-keyboard', 'route-announce'] as const satisfies readonly Namespace[];

export function namespacesFor(page: LocalizedPage): Namespace[] {
  return [...SHELL_NAMESPACES, ...PAGE_NAMESPACES[page]];
}

/** One `hreflang` link: the language it names, and the page's absolute URL in it. */
export interface Alternate {
  hreflang: Locale | 'x-default';
  href: string;
}

/**
 * Every language version of a page, itself included, and `x-default` (the English URL, which also answers a reader whose
 * language has no URL). Search engines drop an hreflang set that is not reciprocal, so every version emits this same
 * list; it depends on the page alone. Empty for a page with one URL.
 */
export function alternatesFor(pathname: string): Alternate[] {
  if (!localizedPageOf(pathname)) return [];
  const english = SITE_URL + pathname;
  return [
    { hreflang: 'en', href: english },
    ...URL_LOCALES.map((l) => ({ hreflang: l, href: SITE_URL + withUrlLocale(l, pathname) })),
    { hreflang: 'x-default', href: english },
  ];
}

/**
 * The rewrite a document at `/<locale>/…` runs its router with. The route tree never sees the language: `/es/games`
 * comes in as `/games`, and a link to `/games` goes out as `/es/games`. A page with one URL goes out unprefixed.
 *
 * Input only strips a prefix from a localized page. `/es/api/…` or `/es/wallet` must not reach a handler or a page
 * under a second address, past every rule that matches on the path; the root route redirects it instead.
 */
export function localeRewrite(locale: UrlLocale) {
  return {
    input: ({ url }: { url: URL }): URL => {
      if (urlLocaleOf(url.pathname) === locale) {
        const page = trimSlash(stripUrlLocale(url.pathname));
        if (localizedPageOf(page)) url.pathname = page;
      }
      return url;
    },
    output: ({ url }: { url: URL }): URL => {
      const page = trimSlash(url.pathname);
      if (localizedPageOf(page)) url.pathname = withUrlLocale(locale, page);
      return url;
    },
  };
}

const trimSlash = (pathname: string) => (pathname.length > 1 ? pathname.replace(/\/+$/, '') || '/' : pathname);

/**
 * The address to load when the reader picks a language on the page at `pathname` (a public pathname), or null to switch
 * in place, as every page without a URL per language does.
 *
 * `prefixed` is the language of the document's own address, if it has one. Such a document keeps that language for as
 * long as it is open (its links are all prefixed with it), so leaving the language always loads a new document, even
 * from a page the reader has since moved to that has one URL.
 */
export function localeSwitchPath(locale: Locale, pathname: string, prefixed: UrlLocale | null): string | null {
  const page = stripUrlLocale(pathname);
  const next =
    localizedPageOf(page) && (URL_LOCALES as readonly string[]).includes(locale)
      ? withUrlLocale(locale as UrlLocale, page)
      : page;
  if (next !== pathname) return next;
  return prefixed && prefixed !== locale ? pathname : null;
}
