import { LOCALES, RTL_LOCALES, type Locale } from '../i18n/config';
import type { PrepaintCtx } from './types';

/**
 * Sets lang/dir on <html> before the body paints, so there is no flash of wrong direction (important for Arabic RTL).
 * An address that names the language (`/es/games`) wins, then the cookie, as on the server. A reader with neither keeps
 * the language the page came in: the server chose it from what their browser asks for.
 */
export function localeStep({ doc, html, urlLocale }: PrepaintCtx): void {
  const m = doc.cookie.match(/(?:^|; )rmh-lang=([^;]+)/);
  const known = (l: string | null | undefined) => !!l && (LOCALES as readonly string[]).indexOf(l) >= 0;
  const wanted = [urlLocale, m && decodeURIComponent(m[1]), html.lang];
  const l = wanted.filter(known)[0] ?? 'en';
  html.lang = l;
  html.setAttribute('dir', RTL_LOCALES.has(l as Locale) ? 'rtl' : 'ltr');
}
