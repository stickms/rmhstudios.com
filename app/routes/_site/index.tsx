/**
 * Home / Feed Page Route (/)
 *
 * Home (Orbit, 2026-12-14): the "RMH Studios Presents" hero, Stations, the "What's new" card and the feed
 * (components/feed/HomeFeed.tsx). The first timeline page is streamed UNAWAITED from the loader so the page paints
 * immediately, and the feed fills as it resolves. The card's items are awaited, briefly (HOME_UPDATES_GRACE_MS), so the
 * card is in the server HTML and never lands later to push the feed down.
 */

import { createFileRoute } from '@tanstack/react-router';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { createServerFn } from '@tanstack/react-start';
import { HomeFeed } from '@/components/feed/HomeFeed';
import { getRequestSession } from '@/lib/auth-session.server';
import { getTimeline } from '@/lib/feed/timeline';
import { getCurrentAnnouncement, hasSeenAnnouncement } from '@/lib/sitewide-announcement.server';
import { getHomeUpdates } from '@/lib/home-updates.server';
import { orFallback } from '@/lib/errors/settle';
import type { HomeUpdates } from '@/lib/home-updates';
import type { SitewideAnnouncementResponse } from '@/lib/sitewide-announcement';
import { trackPromise } from '@/lib/route/tracked-promise';
// The hero's one serif italic accent word (Instrument Serif italic, Latin only, `font-display: swap` over a
// metric-matched local serif italic; app/fonts/CREDITS.md). Not preloaded: the line reads in the stand-in first.
import homeFontsCss from '@/app/fonts/home.css?url';

/** What `GET /api/sitewide-announcement` would answer this viewer, summary only; `undefined` when it failed. */
async function loadAnnouncementState(
  viewerId: string | null,
): Promise<SitewideAnnouncementResponse | undefined> {
  try {
    const current = await getCurrentAnnouncement();
    if (!current) return { announcement: null, seen: false };
    const { content: _content, ...summary } = current;
    const seen = viewerId ? await hasSeenAnnouncement(viewerId, current.id) : false;
    return { announcement: summary, seen };
  } catch {
    return undefined;
  }
}

const PENDING = Symbol('pending');
const ANNOUNCEMENT_GRACE_MS = 150;

// The first feed page is fetched by its own server fn so the loader can return
// it UNAWAITED (deferred): it streams into the feed after the shell instead of
// blocking the initial response.
const fetchInitialFeed = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  const viewerId: string | null = session?.user?.id ?? null;
  // The sitewide announcement is preloaded alongside the first page but never holds it up. It heads the feed, and
  // fetched on its own after hydration it can land above the composer and shove the column down; riding with the posts
  // it lands in the same swap. It is cached ~60s server-side, so it has almost always resolved by the time the timeline
  // has; when it has not, the page goes without it (`undefined`) and the client's own query fetches it.
  const announcementState = loadAnnouncementState(viewerId);
  const feed = await getTimeline({
    userId: viewerId,
    surface: 'foryou',
    filter: 'all',
    cursor: null,
    limit: 15,
    search: null,
  });
  // It gets a short grace once the posts are in (a cold cache is one small query): it heads the page, above the hero, and
  // one that missed the page arrives later under the Stations row instead (HomeFeed), out of the first screen's way.
  const settled = await Promise.race([
    announcementState,
    new Promise<typeof PENDING>((resolve) => setTimeout(() => resolve(PENDING), ANNOUNCEMENT_GRACE_MS)),
  ]);
  return {
    items: feed.items,
    nextCursor: feed.nextCursor,
    hasMore: feed.hasMore,
    mutedWords: feed.mutedWords ?? [],
    announcementState: settled === PENDING ? undefined : settled,
  };
});

/**
 * The read for the "What's new" card gets this long. It is one cached read for every visitor
 * (lib/home-updates.server.ts), well under a millisecond once warm; a cold read that runs past the grace sends the page
 * without the card (null), never with a card that arrives later and moves the feed. The read goes on and warms the
 * cache.
 */
const HOME_UPDATES_GRACE_MS = 250;

const fetchHomeUpdates = createServerFn({ method: 'GET' }).handler(async (): Promise<HomeUpdates | null> => {
  const work = orFallback(getHomeUpdates, null, { source: 'home-updates' });
  return Promise.race([
    work,
    new Promise<null>((resolve) => setTimeout(() => resolve(null), HOME_UPDATES_GRACE_MS)),
  ]);
});

export const Route = createFileRoute('/_site/')({
  // `?q=` is preserved so existing shareable search/hashtag links still resolve.
  validateSearch: (search: Record<string, unknown>): { q?: string } => {
    const q = typeof search.q === 'string' ? search.q.trim() : '';
    return q ? { q } : {};
  },
  staleTime: 60_000,
  // Tracked so a preloaded (hover) or still-fresh feed renders in the click's
  // own commit instead of suspending into the skeleton — see trackPromise.
  // The feed starts first and streams; the card's items (capped at HOME_UPDATES_GRACE_MS) are awaited.
  loader: async () => {
    const initialFeed = trackPromise(fetchInitialFeed());
    return { initialFeed, updates: await fetchHomeUpdates() };
  },
  head: () => ({
    meta: buildMeta({
      title: 'RMH Studios',
      description: 'A social-first home for original games, creative tools, music, learning, and the people making them.',
      path: '/',
    }),
    links: [buildCanonical('/'), { rel: 'stylesheet', href: homeFontsCss }],
  }),
  component: Home,
});

function Home() {
  const { initialFeed, updates } = Route.useLoaderData();
  // On first load the loader never ran here: this is the router's copy of the
  // streamed promise, deserialized from the SSR payload and untracked. Tracking
  // it before `<Await>` reads it lets hydration take the already-streamed page
  // synchronously, so the server-rendered feed hydrates in place instead of
  // suspending and being client-rendered over (docs/archive/2026/performance-audit-2026-10-21.md
  // §Home LCP). Idempotent, and a no-op on the server.
  trackPromise(initialFeed);
  return <HomeFeed initialFeed={initialFeed} updates={updates} />;
}
