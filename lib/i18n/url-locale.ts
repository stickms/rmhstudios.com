import type { Locale } from './config';

/**
 * The languages that have URLs of their own (`/es/games`), and the prefix arithmetic (docs/translations.md).
 *
 * Every language in `LOCALES` but English, which is the unprefixed URL. Which PAGES have a prefixed URL is
 * `localized-paths.ts`.
 *
 * Adding a language to `LOCALES` adds it here (lib/__tests__/localized-urls.test.ts), its paths to the Cloudflare rule
 * (lib/__tests__/anon-html-cache.test.ts prints what is missing) and its `og:locale` to
 * components/i18n/localized-head.ts (docs/translations.md).
 *
 * Tiny and dependency-free on purpose: the pre-paint script, the client entry and the Nitro cache plugin all bundle it.
 */
export type UrlLocale = Exclude<Locale, 'en'>;
export const URL_LOCALES = ['zh', 'ar', 'hi', 'es', 'fr', 'pt', 'ru', 'ja'] as const satisfies readonly UrlLocale[];

/** Matches a language prefix; the first group is the language. */
export const URL_LOCALE_PREFIX = new RegExp(`^/(${URL_LOCALES.join('|')})(?=/|$)`);

/** The language a public pathname names (`/es/games` is `es`), or null for an unprefixed one. */
export function urlLocaleOf(pathname: string): UrlLocale | null {
  return (URL_LOCALE_PREFIX.exec(pathname)?.[1] as UrlLocale | undefined) ?? null;
}

/**
 * The page a public pathname is about, without its language (`/es/games` is `/games`, `/es` is `/`). An unprefixed
 * pathname comes back unchanged. The result always starts with exactly one slash and no backslash, so `/es//evil.com`
 * can never become a redirect to another site.
 */
export function stripUrlLocale(pathname: string): string {
  const m = URL_LOCALE_PREFIX.exec(pathname);
  return m ? pathname.slice(m[0].length).replace(/^[\\/]*/, '/') : pathname;
}

/** The public pathname of a page in a language. The caller has checked the page is localized (`localized-paths.ts`). */
export function withUrlLocale(locale: UrlLocale, pathname: string): string {
  return `/${locale}${pathname === '/' ? '' : pathname}`;
}
