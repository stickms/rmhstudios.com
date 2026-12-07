/**
 * What each redesigned page of RMH Elections loads, and only that page: its stylesheet (bound by `data-page`), its
 * display-face sheet and the preload of that face's Latin file (`font-display: optional` needs the file inside the
 * first-paint window or the fallback stays). Routes read `pageLinks(section)` in `head()`; a page not yet redesigned
 * (a later chunk) returns the Rozha One preload its old stylesheet still sets type in, and nothing else.
 */
import baseCss from './base.css?url';
import overviewCss from './overview.css?url';
import mapCss from './map.css?url';
import racesCss from './races.css?url';
import calendarCss from './calendar.css?url';
import overviewFont from '@/app/fonts/elections-overview.css?url';
import mapFont from '@/app/fonts/elections-map.css?url';
import racesFont from '@/app/fonts/elections-races.css?url';
import calendarFont from '@/app/fonts/elections-calendar.css?url';
import alumniLatin from '@/app/fonts/vendor/@fontsource-variable/alumni-sans/files/alumni-sans-latin-wght-normal.woff2?url';
import epilogueLatin from '@/app/fonts/vendor/@fontsource-variable/epilogue/files/epilogue-latin-wght-normal.woff2?url';
import domineLatin from '@/app/fonts/vendor/@fontsource-variable/domine/files/domine-latin-wght-normal.woff2?url';
import overpassLatin from '@/app/fonts/vendor/@fontsource-variable/overpass/files/overpass-latin-wght-normal.woff2?url';
import rozhaOneLatin from '@/app/fonts/vendor/@fontsource/rozha-one/files/rozha-one-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import type { ElectionSection } from '@/lib/elections/site';

type Key = ElectionSection | 'overview';

const PAGES: Partial<Record<Key, { css: string; font: string; latin: string; color: string }>> = {
  overview: { css: overviewCss, font: overviewFont, latin: alumniLatin, color: '#15130f' },
  map: { css: mapCss, font: mapFont, latin: epilogueLatin, color: '#dfe7e4' },
  races: { css: racesCss, font: racesFont, latin: domineLatin, color: '#efe6d2' },
  calendar: { css: calendarCss, font: calendarFont, latin: overpassLatin, color: '#fdfdfb' },
};

/** Stylesheets and preloads for one page. */
export function pageLinks(key: Key) {
  const p = PAGES[key];
  if (!p) return [preloadFont(rozhaOneLatin)];
  return [
    { rel: 'stylesheet', href: baseCss },
    { rel: 'stylesheet', href: p.font },
    { rel: 'stylesheet', href: p.css },
    preloadFont(p.latin),
  ];
}

/** The browser-bar colour for a page: its own ground. */
export function pageColor(key: Key): string {
  return PAGES[key]?.color ?? '#101418';
}
