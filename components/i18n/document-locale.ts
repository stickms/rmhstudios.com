import { createIsomorphicFn } from '@tanstack/react-start';
import { getRequest } from '@tanstack/react-start/server';
import type { AnyRouter, RouterManagedTag } from '@tanstack/react-router';
import { createLocaleDocument } from '@/components/i18n/locale-document';
import { urlLocaleOf, type UrlLocale } from '@/lib/i18n/url-locale';

/**
 * A document whose own address names its language (`/es/games`; docs/translations.md), or null for every other.
 *
 * It is decided once, from the address the document was loaded at, and holds for as long as the document is open: the
 * reader stays in Spanish while the app moves them to a page with one URL (`/u/ana`) and back. Leaving the language is a
 * new document (components/i18n/switch-locale.ts).
 *
 * Everything it does is behind this object, built in `locale-document.ts`. That module is imported here only by the
 * `.server()` half, which Start's compiler removes from the client graph with its import; the browser loads it as a
 * chunk of its own, and only on a prefixed address (`prepareLocaleDocument`, app/client.tsx). An unprefixed page pays
 * for the pattern test and no more.
 */
export interface LocaleDocument {
  locale: UrlLocale;
  /** The router's `rewrite` option. */
  rewrite: NonNullable<AnyRouter['options']['rewrite']>;
  /** The document head's tags, in this language and with this language's addresses. `rootData` is the root loader's. */
  head: (tags: RouterManagedTag[], rootData: unknown) => RouterManagedTag[];
  /** An unprefixed path with this language in front, for the root loader (app/routes/__root.tsx). */
  publicPath: (path: string) => string;
}

let current: LocaleDocument | null = null;

/** Read once, by `getRouter()`; everything else takes it from the router's context. */
export const documentLocale = createIsomorphicFn()
  .server((): LocaleDocument | null => {
    try {
      const locale = urlLocaleOf(new URL(getRequest().url).pathname);
      return locale && createLocaleDocument(locale);
    } catch {
      // Not inside a request (the start-up warm-up builds a router of its own).
      return null;
    }
  })
  .client((): LocaleDocument | null => current);

/**
 * Browser, before hydration: load the localized half when the address is prefixed. Hydration waits for it, since the
 * router cannot match `/es/games` without it. A failed load is a chunk a deploy has removed, which reloads the page
 * (lib/stale-build.ts); until then the server's markup stands, readable, rather than hydrating into a 404.
 */
export function prepareLocaleDocument(hydrate: () => void): void {
  const locale = urlLocaleOf(window.location.pathname);
  if (!locale) return hydrate();
  void import('@/components/i18n/locale-document').then((m) => {
    current = m.createLocaleDocument(locale);
    hydrate();
  });
}
