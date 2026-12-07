/**
 * What each redesigned page of RMH Elections loads, and only that page: its stylesheet (bound by `data-page`), its
 * display-face sheet and the preload of that face's Latin file (`font-display: optional` needs the file inside the
 * first-paint window or the fallback stays). Routes read `pageLinks(section)` in `head()`; every page is redesigned.
 */
import baseCss from './base.css?url';
import overviewCss from './overview.css?url';
import mapCss from './map.css?url';
import racesCss from './races.css?url';
import calendarCss from './calendar.css?url';
import ballotCss from './ballot.css?url';
import forecastCss from './forecast.css?url';
import leaguesCss from './leagues.css?url';
import newswireCss from './newswire.css?url';
import watchCss from './watch.css?url';
import methodologyCss from './methodology.css?url';
import overviewFont from '@/app/fonts/elections-overview.css?url';
import mapFont from '@/app/fonts/elections-map.css?url';
import racesFont from '@/app/fonts/elections-races.css?url';
import calendarFont from '@/app/fonts/elections-calendar.css?url';
import ballotFont from '@/app/fonts/elections-ballot.css?url';
import forecastFont from '@/app/fonts/elections-forecast.css?url';
import leaguesFont from '@/app/fonts/elections-leagues.css?url';
import newswireFont from '@/app/fonts/elections-newswire.css?url';
import watchFont from '@/app/fonts/elections-watch.css?url';
import methodologyFont from '@/app/fonts/elections-methodology.css?url';
import alumniLatin from '@/app/fonts/vendor/@fontsource-variable/alumni-sans/files/alumni-sans-latin-wght-normal.woff2?url';
import epilogueLatin from '@/app/fonts/vendor/@fontsource-variable/epilogue/files/epilogue-latin-wght-normal.woff2?url';
import domineLatin from '@/app/fonts/vendor/@fontsource-variable/domine/files/domine-latin-wght-normal.woff2?url';
import overpassLatin from '@/app/fonts/vendor/@fontsource-variable/overpass/files/overpass-latin-wght-normal.woff2?url';
import libreFranklinLatin from '@/app/fonts/vendor/@fontsource-variable/libre-franklin/files/libre-franklin-latin-wght-normal.woff2?url';
import alfaLatin from '@/app/fonts/vendor/@fontsource/alfa-slab-one/files/alfa-slab-one-latin-400-normal.woff2?url';
import podkovaLatin from '@/app/fonts/vendor/@fontsource-variable/podkova/files/podkova-latin-wght-normal.woff2?url';
import inconsolataLatin from '@/app/fonts/vendor/@fontsource-variable/inconsolata/files/inconsolata-latin-wght-normal.woff2?url';
import oswaldLatin from '@/app/fonts/vendor/@fontsource-variable/oswald/files/oswald-latin-wght-normal.woff2?url';
import noticiaLatin from '@/app/fonts/vendor/@fontsource/noticia-text/files/noticia-text-latin-700-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import type { ElectionSection } from '@/lib/elections/site';

type Key = ElectionSection | 'overview';

const PAGES: Partial<Record<Key, { css: string; font: string; latin: string; color: string }>> = {
  overview: { css: overviewCss, font: overviewFont, latin: alumniLatin, color: '#15130f' },
  map: { css: mapCss, font: mapFont, latin: epilogueLatin, color: '#dfe7e4' },
  races: { css: racesCss, font: racesFont, latin: domineLatin, color: '#efe6d2' },
  calendar: { css: calendarCss, font: calendarFont, latin: overpassLatin, color: '#fdfdfb' },
  ballot: { css: ballotCss, font: ballotFont, latin: libreFranklinLatin, color: '#e4e1d6' },
  forecast: { css: forecastCss, font: forecastFont, latin: alfaLatin, color: '#f4c430' },
  leagues: { css: leaguesCss, font: leaguesFont, latin: podkovaLatin, color: '#efe9d6' },
  newswire: { css: newswireCss, font: newswireFont, latin: inconsolataLatin, color: '#2b2a27' },
  watch: { css: watchCss, font: watchFont, latin: oswaldLatin, color: '#1a2140' },
  methodology: { css: methodologyCss, font: methodologyFont, latin: noticiaLatin, color: '#d8be96' },
};

/** Stylesheets and preloads for one page. */
export function pageLinks(key: Key) {
  const p = PAGES[key];
  if (!p) return [];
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
