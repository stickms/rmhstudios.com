import type { Locale } from '@/lib/i18n/config';
import { localeSwitchPath } from '@/lib/i18n/localized-paths';
import type { UrlLocale } from '@/lib/i18n/url-locale';
import { useLocaleStore, writeLocaleCookie } from '@/stores/localeStore';

/**
 * The reader picks a language. On a page with a URL per language that means going to its URL; anywhere else the page
 * switches in place, as it always has. Either way the choice is saved in the `rmh-lang` cookie, which is what decides
 * the language of every page with one URL.
 *
 * `documentLocale` is the language of the open document's own address: `router.options.context.localeDocument?.locale`.
 */
export function switchLocale(locale: Locale, documentLocale: UrlLocale | null, win: Window = window): void {
  const { pathname, search, hash } = win.location;
  const to = localeSwitchPath(locale, pathname, documentLocale);
  if (to === null) return useLocaleStore.getState().setLocale(locale);
  writeLocaleCookie(locale, win.document);
  // `assign` to the address already open only scrolls when it has a fragment, so that case is a reload.
  if (to === pathname) win.location.reload();
  else win.location.assign(to + search + hash);
}
