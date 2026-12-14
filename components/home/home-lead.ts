import type { FeedItem } from '@/lib/feed-types';

/**
 * What Home lifts out of the first page of the For You timeline and shows above the feed (Orbit, 2026-12-14):
 * `hero`, the feed's first release that has a picture (a banner, else its cover). It is the same release the feed
 * used to lead with (`releaseDensity(item, 0) === 'lead'`), now drawn as the page's hero deck. The studio's other games
 * stay in the feed, where they make its "RMH Studios Presents" shelf (the second cut moved the feed up the page, and a row
 * of covers above it pushed it off a phone's first screen).
 *
 * Picked from ONE list, the first page, and frozen there, so the hero and the feed below agree on what was lifted out
 * (`leadIds`) and nothing is shown twice. A pure function: the server and the client pick the same lead from the same
 * page, so the SSR markup and hydration match.
 */
export interface HomeLead {
  hero: FeedItem | null;
}

export function pickLead(items: readonly FeedItem[]): HomeLead {
  for (const item of items) {
    if (item.type === 'rmhark') continue;
    if (item.bannerPath ?? item.imagePath) return { hero: item };
  }
  return { hero: null };
}

/** The ids Home shows above the feed, which the feed then leaves out. */
export function leadIds(lead: HomeLead | null): ReadonlySet<string> {
  const ids = new Set<string>();
  if (lead?.hero) ids.add(lead.hero.id);
  return ids;
}
