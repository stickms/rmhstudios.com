/**
 * Bundle entry for the generated head script (scripts/build-prepaint.ts).
 * Reads the `rmh-prepaint` JSON config block that precedes it, then runs the
 * steps. Everything here is guarded: a missing or corrupt config leaves `cfg`
 * empty and the steps that need it skip themselves.
 */
import { URL_LOCALE_PREFIX, type UrlLocale } from '../i18n/url-locale';
import { prepaint } from './index';
import type { PrepaintConfig } from './types';

(function () {
  let cfg: PrepaintConfig = {};
  try {
    const el = document.getElementById('rmh-prepaint');
    if (el && el.textContent) cfg = JSON.parse(el.textContent);
  } catch {
    /* no config: config-free steps still run */
  }
  // The address may name the language (`/es/games`); every step but the locale's works in the page's own path.
  let path = '';
  let urlLocale: UrlLocale | null = null;
  try {
    path = location.pathname;
    const m = URL_LOCALE_PREFIX.exec(path);
    if (m) {
      urlLocale = m[1] as UrlLocale;
      path = path.slice(m[0].length) || '/';
    }
    // The router runs this script again when a client navigation re-emits it, and by then a Spanish document may be at
    // a page with one URL (`/u/ana`). The document keeps the language it was loaded in (components/i18n/document-locale.ts).
    const doc = window as Window & { __rmhUrlLocale?: UrlLocale | null };
    urlLocale = doc.__rmhUrlLocale ??= urlLocale;
  } catch {
    /* no location */
  }
  prepaint({
    doc: document,
    html: document.documentElement,
    win: typeof window === 'undefined' ? ({} as Window) : window,
    nav: typeof navigator === 'undefined' ? ({} as Navigator) : navigator,
    path,
    urlLocale,
    cfg,
  });
})();
