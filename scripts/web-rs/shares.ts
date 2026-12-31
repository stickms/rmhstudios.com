/** What the Rust server needs for the feeds and sitemaps (web-rs/crates/shares), from the TypeScript lists themselves. */
import { games } from '@/lib/catalog';
import { currentCycle } from '@/lib/elections/calendar';
import { isFeedWindow } from '@/lib/elections/feed';
import { isOffSite } from '@/lib/games/library';
import { SITE_URL } from '@/lib/seo';
import { electionsSitemapEntry, renderUrlEntry, withLocalizedUrls, type SitemapEntry } from '@/lib/sitemap';

const DAY = 86_400_000;

/** From and until of each window the sitemap promotes `/elections` in, for the next dozen years. */
function windows(now: Date): [number, number][] {
  const out: [number, number][] = [];
  for (let year = now.getUTCFullYear(); year < now.getUTCFullYear() + 12; year += 1) {
    const cycle = currentCycle(new Date(Date.UTC(year, 0, 1)));
    const day = Date.parse(`${cycle.date}T12:00:00Z`);
    const inside = (at: number) => isFeedWindow(cycle, new Date(at));
    if (out.some(([from, until]) => day >= from && day < until) || !inside(day)) continue;
    // The first moment that `is`, between one that is not and one that is.
    const first = (not: number, is: number, holds: boolean): number => {
      while (is - not > 1) {
        const middle = Math.floor((not + is) / 2);
        if (inside(middle) === holds) is = middle;
        else not = middle;
      }
      return is;
    };
    out.push([first(day - 120 * DAY, day, true), first(day, day + 30 * DAY, false)]);
  }
  return out;
}

export async function shares() {
  // Only the pages' section is asked for, which reads no database. The module that holds it will not load without an
  // address for one, which a build does not have, and no connection is made before a query.
  process.env.DATABASE_URL ||= 'postgres://build:build@127.0.0.1:1/build';
  const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
  const entries = await SITEMAP_SECTIONS.pages.page(0, SITEMAP_SECTIONS.pages.cap);
  const render = (entry: SitemapEntry) => renderUrlEntry(entry, SITE_URL);
  const now = new Date();
  const spans = windows(now);
  const elections = (at: number) => withLocalizedUrls([electionsSitemapEntry(new Date(at))]);
  const open = elections(spans[0]![0]);
  const closed = elections(spans[0]![0] - 1);
  const places = closed.map((entry) => {
    const at = entries.findIndex((other) => other.loc === entry.loc);
    if (at < 0) throw new Error(`the sitemap has no ${entry.loc}`);
    return at;
  });
  return {
    // As outside a window, whenever this was built.
    pages: entries.map((entry, at) => render(places.includes(at) ? closed[places.indexOf(at)]! : entry)),
    elections: { windows: spans, open: open.map((entry, i) => [places[i]!, render(entry)]) },
    games: Object.fromEntries(games.filter((game) => !isOffSite(game.href)).map((game) => [game.id, game.title])),
  };
}
