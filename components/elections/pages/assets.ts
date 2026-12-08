/**
 * What each redesigned page of RMH Elections loads, and only that page: its stylesheet (bound by `data-page`). The
 * site's three faces load once, in `app/fonts/elections.css`, from the layout route. Routes read `pageLinks(section)`
 * in `head()`; every page is redesigned.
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
import type { ElectionSection } from '@/lib/elections/site';

type Key = ElectionSection | 'overview';

/** The newsprint every page prints on; the one dark page is Watch, in the bar's ink. */
const PAPER = '#ebebe6';
const INK = '#16181b';

const PAGES: Partial<Record<Key, { css: string; color: string }>> = {
  overview: { css: overviewCss, color: PAPER },
  map: { css: mapCss, color: PAPER },
  races: { css: racesCss, color: PAPER },
  calendar: { css: calendarCss, color: PAPER },
  ballot: { css: ballotCss, color: PAPER },
  forecast: { css: forecastCss, color: PAPER },
  leagues: { css: leaguesCss, color: PAPER },
  newswire: { css: newswireCss, color: PAPER },
  watch: { css: watchCss, color: INK },
  methodology: { css: methodologyCss, color: PAPER },
};

/** Stylesheets for one page. */
export function pageLinks(key: Key) {
  const p = PAGES[key];
  if (!p) return [];
  return [
    { rel: 'stylesheet', href: baseCss },
    { rel: 'stylesheet', href: p.css },
  ];
}

/** The browser-bar colour for a page: its own ground. */
export function pageColor(key: Key): string {
  return PAGES[key]?.color ?? PAPER;
}
