import type { FeedItem } from '@/lib/feed-types';

/**
 * What Home lifts out of the first page of the For You timeline and shows above the feed (Orbit, 2026-12-14):
 *
 *  - `hero`: the feed's first release that has a picture (a banner, else its cover). It is the same release the feed
 *    used to lead with (`releaseDensity(item, 0) === 'lead'`), now drawn as the page's hero.
 *  - `games`: the games and apps that follow it on that page, each with its 2:3 cover, in the feed's order, up to
 *    {@link FEATURED_MAX}. They are the "From the studio" shelf, drawn as the featured games.
 *
 * Both are picked from ONE list, the first page, and frozen there, so the hero and the feed below agree on which
 * releases were lifted out (`leadIds`) and nothing is shown twice. A pure function: the server and the client pick the
 * same lead from the same page, so the SSR markup and hydration match.
 */
export interface HomeLead {
  hero: FeedItem | null;
  games: FeedItem[];
}

/** The most games the row shows: two screens of cards on a phone, a scroll's worth on a desktop. */
export const FEATURED_MAX = 8;

const isProduct = (item: FeedItem) => item.type === 'game_announcement' || item.type === 'app_announcement';

export function pickLead(items: readonly FeedItem[]): HomeLead {
  let hero: FeedItem | null = null;
  const games: FeedItem[] = [];
  for (const item of items) {
    if (item.type === 'rmhark') continue;
    if (!hero && (item.bannerPath ?? item.imagePath)) {
      hero = item;
      continue;
    }
    if (games.length < FEATURED_MAX && isProduct(item) && item.imagePath && item.id !== hero?.id) games.push(item);
  }
  return { hero, games };
}

/** The ids Home shows above the feed, which the feed then leaves out. */
export function leadIds(lead: HomeLead | null): ReadonlySet<string> {
  const ids = new Set<string>();
  if (!lead) return ids;
  if (lead.hero) ids.add(lead.hero.id);
  for (const g of lead.games) ids.add(g.id);
  return ids;
}
