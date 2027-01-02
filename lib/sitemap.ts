/**
 * The sitemap route registry — what is discoverable, and what deliberately isn't.
 *
 * Every page route on the site is classified here exactly once, and
 * `lib/__tests__/sitemap-coverage.test.ts` fails the build when a route exists
 * that this file doesn't mention. That gate is the whole point: the previous
 * sitemap was a hand-written list of fourteen paths that nobody revisited as the
 * site grew, so it drifted into advertising `/games` and `/apps` (routes that do
 * not exist — both 404), `/blog` and `/user-builds` (both redirect), while
 * omitting user profiles, posts, vibe pages, communities and ~60 static pages
 * entirely. A list that can silently go stale will.
 *
 * Client-safe: no database, no `node:*`. The DB-backed halves live in
 * `lib/sitemap.server.ts`.
 */

import { isOffSite } from '@/lib/games/library';
import { currentCycle } from '@/lib/elections/calendar';
import { isFeedWindow } from '@/lib/elections/feed';
import { games, apps } from '@/lib/catalog';
import { TOOLS } from '@/lib/toolbox/catalog';
import { alternatesFor, localizedPageOf, type Alternate } from '@/lib/i18n/localized-paths';
import { URL_LOCALES, withUrlLocale } from '@/lib/i18n/url-locale';

/** One `<url>` in a sitemap. */
import { VERTICALS, verticalPriority } from '@/lib/verticals';

export interface SitemapEntry {
  loc: string;
  lastmod?: Date | string;
  changefreq?: 'always' | 'hourly' | 'daily' | 'weekly' | 'monthly' | 'yearly' | 'never';
  priority?: number;
  /** Every language version of the page, itself included, as `hreflang` links (docs/translations.md). */
  alternates?: Alternate[];
}

/**
 * Hard ceiling from the sitemap protocol: 50,000 URLs (and 50MB uncompressed)
 * per file. We chunk at 40,000 so a section can grow ~25% between deploys
 * without a chunk silently overflowing and invalidating the whole file.
 */
export const SITEMAP_CHUNK_SIZE = 40_000;

// ─────────────────────────── static routes ───────────────────────────

/**
 * Every static (non-parameterised) route that should be indexed.
 *
 * `priority` is relative-within-site only — it tells a crawler how to spend its
 * budget here, and means nothing across domains. The tiers: 1.0 home · 0.8 the
 * hubs people land on from search · 0.6 first-party games and apps · 0.5
 * secondary surfaces · 0.3 corporate/legal.
 */
/** Every vertical page, derived from the one place a vertical is declared. */
/** The Toolbox hub and every tool, derived from its catalog (lib/toolbox/catalog.ts). */
const TOOLBOX_SITEMAP: SitemapEntry[] = [
  { loc: '/tools', changefreq: 'monthly', priority: 0.5 },
  ...TOOLS.map((tool): SitemapEntry => ({ loc: `/tools/${tool.slug}`, changefreq: 'yearly', priority: 0.4 })),
];

const VERTICAL_ROUTES: SitemapEntry[] = VERTICALS.flatMap((v) =>
  v.pages.map((page) => ({
    loc: page.segment ? `${v.base}/${page.segment}` : v.base,
    changefreq: page.cadence,
    priority: verticalPriority(page),
  })),
);

/** `/elections`, promoted only inside the window the feed card uses (lib/elections/feed.ts). */
export function electionsSitemapEntry(now: Date = new Date()): SitemapEntry {
  return isFeedWindow(currentCycle(now), now)
    ? {
        loc: '/elections',
        changefreq: 'hourly',
        priority: 0.8,
      }
    : {
        loc: '/elections',
        changefreq: 'weekly',
        priority: 0.4,
      };
}

export const STATIC_ROUTES: SitemapEntry[] = [
  {
    loc: '/',
    changefreq: 'daily',
    priority: 1.0,
  },

  // Primary hubs. `/games` is the public catalog index (the library, games and
  // apps together; `/apps` redirects to it, so it is not listed). It was listed
  // here for a long time with nothing behind it, then dropped when that was
  // found, and now exists. `/create` is the creator half of the
  // same catalog and stays listed — and now that its tabs are real routes
  // rather than `?tab=` values, the two public ones are their own URLs with
  // their own canonicals, so they are listed too. (`/create/earnings` is not:
  // it is one viewer's own dashboard — see EXCLUDED_ROUTES.)
  {
    loc: '/games',
    changefreq: 'weekly',
    priority: 0.9,
  },
  {
    loc: '/arcade',
    changefreq: 'daily',
    priority: 0.6,
  },
  // RMH Deadlock: the RMH Stack's figures, the leaders and the daily briefing; it changes with every game.
  {
    loc: '/deadlock',
    changefreq: 'daily',
    priority: 0.5,
  },
  // The stack's members: callsigns, bios and records.
  {
    loc: '/deadlock/stack',
    changefreq: 'weekly',
    priority: 0.4,
  },
  // The game-wide pages: hero and item figures, community builds, leaderboards and patch notes.
  { loc: '/deadlock/heroes', changefreq: 'daily', priority: 0.4 },
  { loc: '/deadlock/items', changefreq: 'daily', priority: 0.3 },
  { loc: '/deadlock/builds', changefreq: 'daily', priority: 0.3 },
  { loc: '/deadlock/leaderboard', changefreq: 'daily', priority: 0.3 },
  { loc: '/deadlock/patches', changefreq: 'weekly', priority: 0.3 },
  // Ranked, tournaments, speedruns, wagers and the player leaderboard, one tab each.
  {
    loc: '/compete',
    changefreq: 'daily',
    priority: 0.6,
  },
  {
    loc: '/rmhbox-packs',
    changefreq: 'weekly',
    priority: 0.4,
  },
  {
    loc: '/create',
    changefreq: 'daily',
    priority: 0.8,
  },
  {
    loc: '/create/builds',
    changefreq: 'daily',
    priority: 0.7,
  },
  {
    loc: '/create/personas',
    changefreq: 'weekly',
    priority: 0.6,
  },
  {
    loc: '/explore',
    changefreq: 'daily',
    priority: 0.8,
  },
  {
    loc: '/library',
    changefreq: 'daily',
    priority: 0.8,
  },
  {
    loc: '/news',
    changefreq: 'daily',
    priority: 0.8,
  },
  {
    loc: '/communities',
    changefreq: 'daily',
    priority: 0.8,
  },
  {
    loc: '/rings',
    changefreq: 'weekly',
    priority: 0.4,
  },
  // RMH Med Schools lives under the Services hub, not the catalog, so both pages are listed here permanently (owner O1).
  {
    loc: '/med',
    changefreq: 'daily',
    priority: 0.7,
  },
  {
    loc: '/med/live',
    changefreq: 'hourly',
    priority: 0.5,
  },
  // `/rmhladder`, `/homes` and `/rmhcode` are apps, so `catalogRoutes()`
  // already emits them — listing them here too would put the same URL in the
  // sitemap twice, which Search Console reports as a warning.
  {
    loc: '/rmhladder/jobs',
    changefreq: 'daily',
    priority: 0.8,
  },
  {
    loc: '/homes/rent-split',
    changefreq: 'monthly',
    priority: 0.4,
  },
  // The TF2 menu and its workshop (HUDs + loadouts), a public, regularly changing listing. The game, the HUD editor and
  // the loadout previewer (`/tf2/play`, `/tf2/hud-editor`, `/tf2/loadout`) are catalog entries: `catalogRoutes()` emits them.
  {
    loc: '/tf2',
    changefreq: 'monthly',
    priority: 0.6,
  },
  {
    loc: '/tf2/workshop',
    changefreq: 'daily',
    priority: 0.6,
  },

  // Secondary site surfaces.
  //
  // Absent on purpose: `/arcade`, `/leaderboard`, `/events`, `/market`,
  // `/shop`, `/pricing`, `/personas`, `/playlists`, `/spaces` and `/v` all look
  // like destinations in the nav but are `beforeLoad` redirects into a tab or
  // section of `/games`, `/create`, `/store`, `/communities` or `/library`.
  // They are in
  // `EXCLUDED_ROUTES` as redirects; the pages they land on are listed here
  // instead. `/shop` and `/pricing` joined that list late — they were listed
  // here *and* self-canonical while `/store` was too, so one catalog and one
  // pricing table each claimed two canonical URLs.
  // Community-made packs: a public browse surface, so it's indexable.
  {
    loc: '/emoji-packs',
    changefreq: 'weekly',
    priority: 0.5,
  },
  {
    loc: '/groups',
    changefreq: 'weekly',
    priority: 0.5,
  },
  {
    loc: '/help',
    changefreq: 'monthly',
    priority: 0.6,
  },
  {
    loc: '/site-history',
    changefreq: 'monthly',
    priority: 0.5,
  },
  {
    loc: '/predictions',
    changefreq: 'daily',
    priority: 0.5,
  },
  // RMexcHange's public pages beside the trading screen (the screen itself is a catalog route).
  {
    loc: '/rmexchange/leaderboard',
    changefreq: 'daily',
    priority: 0.4,
  },
  {
    loc: '/rmexchange/street',
    changefreq: 'weekly',
    priority: 0.3,
  },
  {
    loc: '/rmexchange/api',
    changefreq: 'monthly',
    priority: 0.3,
  },
  // The question of the day and its answers (posts-plus X4): new content daily.
  {
    loc: '/qotd',
    changefreq: 'daily',
    priority: 0.5,
  },
  // The Toolbox (docs/autonomous/sprint-01): the hub and its twenty client-side tools.
  ...TOOLBOX_SITEMAP,
  // P18 delight: public timeline of site eras, and the daily nominated photo.
  {
    loc: '/museum',
    changefreq: 'monthly',
    priority: 0.4,
  },
  // P19 Z5: community pixel canvas (live board, timelapse after the event).
  {
    loc: '/canvas',
    changefreq: 'weekly',
    priority: 0.4,
  },
  {
    loc: '/photo-of-the-day',
    changefreq: 'daily',
    priority: 0.4,
  },
  // The Kaikai Debt Counter. `daily` rather than `weekly` despite being a joke:
  // the log grows every time anyone adds a line or scrolls past the frontier,
  // so the page's content genuinely changes faster than most of this list.
  {
    loc: '/jams',
    changefreq: 'daily',
    priority: 0.5,
  },
  {
    loc: '/kaikaidebtcounter',
    changefreq: 'daily',
    priority: 0.4,
  },
  {
    loc: '/quotes',
    changefreq: 'weekly',
    priority: 0.4,
  },
  {
    loc: '/roadmap',
    changefreq: 'weekly',
    priority: 0.5,
  },
  {
    loc: '/services',
    changefreq: 'monthly',
    priority: 0.6,
  },
  {
    loc: '/store',
    changefreq: 'weekly',
    priority: 0.5,
  },
  {
    loc: '/study',
    changefreq: 'weekly',
    priority: 0.5,
  },
  {
    loc: '/study/browse',
    changefreq: 'daily',
    priority: 0.5,
  },
  {
    loc: '/ventures',
    changefreq: 'monthly',
    priority: 0.6,
  },

  // The calendar (the programming grid, game nights and every public event).
  // `daily` because that is literally what it is: a page whose whole value
  // is that today's contents differ from yesterday's.
  {
    loc: '/calendar',
    changefreq: 'daily',
    priority: 0.7,
  },

  // Developer platform — the API is a promotable product surface.
  {
    loc: '/developer',
    changefreq: 'weekly',
    priority: 0.6,
  },
  {
    loc: '/developer/ai-practices',
    changefreq: 'monthly',
    priority: 0.4,
  },
  {
    loc: '/developer/explorer',
    changefreq: 'monthly',
    priority: 0.4,
  },

  // The separately-branded arms are DERIVED from `lib/verticals.ts` rather than
  // listed here (K2). Eleven microsites shipped in six weeks and this block was
  // hand-extended each time — twice by a follow-up commit, after the coverage
  // test below caught the omission in CI rather than in review. One declaration
  // per vertical means microsite #12 is crawlable because it exists, not
  // because somebody also remembered to edit this file.
  ...VERTICAL_ROUTES,

  // Campaigns and standalone statements.
  {
    loc: '/black-lives-matter',
    changefreq: 'yearly',
    priority: 0.3,
  },
  // The two RMH Research reports that render outside the microsite's layout (the
  // microsite's own pages come from VERTICALS, its papers, authors and fields from
  // `researchSitemapRoutes()` in the pages section).
  {
    loc: '/rmh-research/reports',
    changefreq: 'monthly',
    priority: 0.3,
  },
  {
    loc: '/rmh-research/reports/feature-leak',
    changefreq: 'yearly',
    priority: 0.3,
  },
  // The election hub: results change by the minute around Election Day, so it is crawled
  // often then, and like any other reference page the rest of the two years.
  electionsSitemapEntry(),

  // Engineering/design write-ups. Real content, and the kind that earns links.
  {
    loc: '/design',
    changefreq: 'monthly',
    priority: 0.5,
  },
  {
    loc: '/rmh-research/reports/optimization',
    changefreq: 'monthly',
    priority: 0.4,
  },
  {
    loc: '/security',
    changefreq: 'monthly',
    priority: 0.4,
  },

  // Legal. Low priority, but they must be crawlable — several app stores and
  // payment processors check that the linked policy actually resolves.
  {
    loc: '/privacy',
    changefreq: 'yearly',
    priority: 0.3,
  },
  {
    loc: '/terms',
    changefreq: 'yearly',
    priority: 0.3,
  },
  {
    loc: '/cookies',
    changefreq: 'yearly',
    priority: 0.3,
  },
  {
    loc: '/copyright',
    changefreq: 'yearly',
    priority: 0.3,
  },
  {
    loc: '/credits',
    changefreq: 'monthly',
    priority: 0.3,
  },

  // Sprint 11 (docs/autonomous/sprint-11/plan.md §Anchors)
  // s11-05 lights-out-maker
  // (/lights-out/boards)
  {
    loc: '/lights-out/boards',
    changefreq: 'daily',
    priority: 0.5,
  },

  // Sprint 13 (docs/autonomous/sprint-13/plan.md §Anchors)
  // s13-12 news-stories
  // (/news/stories, with its card)
  {
    loc: '/news/stories',
    changefreq: 'daily',
    priority: 0.5,
  },
];

// ────────────────────── games, apps and their hubs ──────────────────────

/**
 * The playable/usable route for every listed first-party game and app, plus the
 * `/games/{id}` hub that carries the per-game meta, reviews and VideoGame
 * JSON-LD. External entries (Steam, Discord) are skipped — they aren't ours to
 * list. `/rmhbox/minigames` is included because it is a real content page.
 */
export function catalogRoutes(): SitemapEntry[] {
  const entries: SitemapEntry[] = [];

  for (const g of games) {
    if (!g.href.startsWith('/') || g.unlisted) continue;
    entries.push({
      loc: g.href,
      changefreq: 'weekly',
      priority: 0.6,
    });
    // The hub is the indexable landing page: the playable route is a
    // full-screen canvas with nothing for a crawler to read.
    entries.push({
      loc: `/games/${g.id}`,
      changefreq: 'weekly',
      priority: 0.6,
    });
    // Its store page: screenshots, features and reviews. A service is on /services and has none.
    if (!g.service) {
      entries.push({
        loc: `/games/store/${g.id}`,
        changefreq: 'weekly',
        priority: 0.5,
      });
    }
    // Its patch notes; an app, or a title played elsewhere, has none.
    if (!isOffSite(g.href)) {
      entries.push({
        loc: `/games/${g.id}/updates`,
        changefreq: 'weekly',
        priority: 0.4,
      });
    }
    // Curated-build detail pages mirror the catalog and carry the long copy.
    entries.push({
      loc: `/builds/${g.id}`,
      changefreq: 'monthly',
      priority: 0.4,
    });
  }

  for (const a of apps) {
    if (!a.href.startsWith('/') || a.unlisted || a.hidden) continue;
    entries.push({
      loc: a.href,
      changefreq: 'weekly',
      priority: 0.6,
    });
    if (!a.service) {
      entries.push({
        loc: `/games/store/${a.id}`,
        changefreq: 'weekly',
        priority: 0.5,
      });
    }
    entries.push({
      loc: `/builds/${a.id}`,
      changefreq: 'monthly',
      priority: 0.4,
    });
  }

  entries.push({
    loc: '/rmhbox/minigames',
    changefreq: 'monthly',
    priority: 0.4,
  });

  // A game and an app could in principle share an id; de-dupe on `loc` so the
  // same URL is never emitted twice (a validation warning in Search Console).
  const seen = new Set<string>();
  return entries.filter((e) => (seen.has(e.loc) ? false : (seen.add(e.loc), true)));
}

/**
 * A section's entries with the pages that have a URL per language expanded: the page itself, then its address in each
 * language, all carrying the same `hreflang` links the pages' own heads do. `STATIC_ROUTES` and `catalogRoutes()` stay
 * lists of pages, one per route.
 */
export function withLocalizedUrls(entries: readonly SitemapEntry[]): SitemapEntry[] {
  return entries.flatMap((entry) => {
    if (!localizedPageOf(entry.loc)) return [entry];
    const alternates = alternatesFor(entry.loc);
    return [
      { ...entry, alternates },
      ...URL_LOCALES.map((locale) => ({ ...entry, loc: withUrlLocale(locale, entry.loc), alternates })),
    ];
  });
}

// ─────────────────────── deliberately not indexed ───────────────────────

/**
 * Why a route is absent from the sitemap. The reason is not decoration — the
 * coverage test prints it, so whoever trips the gate can tell at a glance
 * whether their new route belongs in `STATIC_ROUTES` or here.
 */
export type ExclusionReason =
  /** Requires a session; a crawler only ever sees the login redirect. */
  | 'auth-gated'
  /** Personal to one viewer — inbox, wallet, drafts, settings. */
  | 'personal'
  /** Admin-only. */
  | 'admin'
  /** Only redirects somewhere else. Listing it would advertise a redirect. */
  | 'redirect'
  /** Public, but intentionally not indexed (embeds, easter eggs, tooling). */
  | 'noindex'
  /** An ephemeral realtime room — a lobby id that is dead within the hour. */
  | 'ephemeral'
  /** Alias of a canonical URL that IS listed. */
  | 'duplicate';

/**
 * Static routes that are not in the sitemap, and why.
 *
 * Keyed by the route's `fullPath` with any trailing slash stripped.
 */
export const EXCLUDED_ROUTES: Record<string, ExclusionReason> = {
  // ── personal / auth-gated ──
  '/analytics': 'personal',
  '/daily/stats': 'personal',
  '/create/earnings': 'personal', // the viewer's own coins, views and payouts
  '/drafts': 'personal',
  '/follows': 'personal',
  '/study/stats': 'personal', // the member's own review statistics
  '/med/tracker': 'personal', // the member's private application tracker (noindex)
  '/rmh-research/library': 'auth-gated', // the member's own saved papers; signed out, a crawler sees only the sign-in panel (noindex)
  '/rmh-research/topics': 'auth-gated', // a member's topic lists; signed out, a crawler sees only the sign-in panel (noindex)
  '/med/ask': 'personal', // signed-in Q&A (noindex)
  '/deadlock/ask': 'personal', // the signed-in build advisor (noindex)
  '/deadlock/my-builds': 'personal', // the member's own builds and saves (noindex)
  '/deadlock/editor': 'personal', // the signed-in build editor (noindex)
  '/med/practice': 'noindex', // interview practice (noindex)
  '/med/lists': 'personal', // the member's private saved lists and preferences (noindex)
  '/med/lists/build': 'personal', // the signed-in AI list builder (noindex)
  '/med/stats': 'personal', // the member's private applicant stats (noindex)
  '/rmexchange/account': 'personal', // the member's own exchange balance and settings (noindex)
  '/connections/new': 'personal', // signed-in authoring form
  '/games/trades': 'personal', // the viewer's own offers
  '/games/market': 'noindex', // card listings change by the minute and are behind sign-in to act on
  '/games/marketplace': 'noindex', // Steam-framed copy of the /store market tab; listings change by the minute
  '/games/membership': 'noindex', // Steam-framed copy of /store?tab=membership; /store is the indexed page
  '/games/shop': 'noindex', // Steam-framed copy of the /store coin shop; /store is the indexed page
  '/games/store': 'noindex', // discovery page; filters and search make a URL per query
  '/games/inventory': 'personal', // the viewer's own trading cards and badges
  '/developer/webhooks': 'personal', // the member's own webhook endpoints and delivery log
  '/out': 'noindex', // link-warning interstitial; the destination rides in ?url=
  '/safety/pile-on': 'personal', // the author's one-tap notice from a notification
  '/history': 'personal',
  '/rmhmusic/practice': 'personal', // the learner's own card reviews, behind sign-in
  '/rmhmusic/credits': 'auth-gated', // the sampled sounds' licence notices, inside the signed-in app
  '/rmhmusic/daily': 'personal', // the Daily challenge board: the learner's own place and other members' scores, behind sign-in
  '/rmhmusic/friends': 'personal', // the learner's social switches, friends' progress and shared links, behind sign-in
  '/rmhmusic/sprint': 'personal', // the learner's own sight reading runs and scores, behind sign-in
  '/rmhmusic/tuner': 'auth-gated', // the tuner and note reader, inside the signed-in app
  '/rmhmusic/songs': 'personal', // the songs library: the learner's songs and folders and a search of public songs, behind sign-in
  '/rmhmusic/songs/new': 'personal', // the new-song form, behind sign-in
  '/rmhmusic/songs/import': 'personal', // sheet-music import, behind sign-in
  '/rmhmusic/songs/transcribe': 'personal', // audio to score, behind sign-in
  '/rmhmusic/history': 'personal', // the learner's own practice log and song attempts, behind sign-in
  '/rmhmusic/insights': 'personal', // the learner's own due counts, weak and strong spots and practice settings, behind sign-in
  '/rmhmusic/today': 'personal', // what the learner's own cards have due across the drills, behind sign-in
  '/messages': 'personal',
  '/progress': 'personal',
  '/reading': 'redirect', // → /library?view=reading (My reading became a library view; ?tab= carried across)
  '/saves': 'personal',
  '/feeds': 'personal', // the viewer's own custom feeds and subscriptions (P03 A4)
  '/series': 'personal', // the viewer's own series and the ones they follow
  '/sections': 'noindex', // the no-script list of the navigator's destinations; a shell page, not content
  '/share': 'personal',
  '/wallet': 'personal',
  '/trash': 'personal',
  '/homes/manage': 'personal',
  '/homes/submit': 'auth-gated',
  '/rmh-cars/drive': 'auth-gated', // the driver app, behind sign-in
  '/rmh-cars/ride': 'auth-gated', // the rider app, behind sign-in
  '/rmhladder/alerts': 'personal',
  '/rmhladder/health': 'personal',
  '/rmhladder/pipeline': 'personal',
  '/rmhladder/referrals': 'personal',
  '/rmhladder/resume': 'personal',
  '/rmhladder/review': 'personal',
  '/rmhladder/settings': 'personal',
  '/rmhladder/offers': 'personal', // s03-17 ladder-offers (a static path, so it is here and not under the dynamic-route anchor)
  '/rmhladder/insights': 'personal', // s03-18 ladder-insights (a static path, so it is here and not under the dynamic-route anchor)
  // Sprint 04 static personal paths (docs/autonomous/sprint-04/plan.md §Anchors)
  // s04-01 replay-library
  '/settings/replays': 'personal',

  // s04-11 achievement-compare
  '/progress/compare': 'personal',

  // s04-16 message-requests
  '/messages/requests': 'personal',

  // Sprint 05 static personal paths (docs/autonomous/sprint-05/plan.md §Anchors)
  // s05-14 blocked-muted-accounts
  '/settings/blocked': 'personal',

  // Sprint 06 static personal paths (docs/autonomous/sprint-06/plan.md §Anchors)
  // s06-05 feedback-inbox
  '/settings/feedback': 'personal',

  // Sprint 07 static personal paths (docs/autonomous/sprint-07/plan.md §Anchors)
  // s07-02 game-assists
  // (/settings/game-assists)
  '/settings/game-assists': 'personal',

  // s07-03 device-data
  // (/settings/device)
  '/settings/device': 'personal',

  // s07-08 study-queue
  // (/study/review)
  '/study/review': 'personal',

  // Sprint 08 (docs/autonomous/sprint-08/plan.md §Anchors)
  // s08-08 admin-api-oversight
  // (/admin/api-keys, 'admin')
  '/admin/api-keys': 'admin',

  // s08-17 rss-feeds
  // (only if the coverage test lists feed routes)

  // s08-18 admin-spam-sweep
  // (/admin/sweeps, 'admin')
  '/admin/sweeps': 'admin',

  // Sprint 09 (docs/autonomous/sprint-09/plan.md §Anchors)
  // s09-12 media-sweep
  '/admin/media-sweep': 'admin',

  // Sprint 10 (docs/autonomous/sprint-10/plan.md §Anchors)
  // s10-05 type-texts
  '/rmhtype/texts': 'personal',
  // (/rmhtype/texts, 'personal')

  // s10-08 profile-preview
  '/settings/preview': 'personal',
  // (/settings/preview, 'personal')

  // s10-15 admin-webhooks
  '/admin/webhooks': 'admin',
  // (/admin/webhooks, 'admin')

  // s10-16 speedrun-queue
  '/admin/speedruns': 'admin',
  // (/admin/speedruns, 'admin')

  // s10-17 admin-communities
  '/admin/communities': 'admin',
  // (/admin/communities, 'admin')

  // Sprint 11 (docs/autonomous/sprint-11/plan.md §Anchors)
  // s11-05 lights-out-maker
  // (/lights-out/new, 'personal')
  '/lights-out/new': 'personal', // signed-in authoring form

  // s11-12 type-challenges
  // (/rmhtype/challenges, 'personal')
  '/rmhtype/challenges': 'personal', // signed-in; a member's own challenges

  // Sprint 12 (docs/autonomous/sprint-12/plan.md §Anchors)
  // s12-06 connections-maker
  // (/connections/mine, 'personal')
  '/connections/mine': 'personal', // a member's own grids and drafts, behind sign-in

  // s12-10 homes-compare
  // (/homes/compare, 'personal')
  '/homes/compare': 'personal', // the member's own saved homes side by side, behind sign-in

  // s12-14 admin-deletions
  // (/admin/deletions, 'admin')
  '/admin/deletions': 'admin',

  // Sprint 13 (docs/autonomous/sprint-13/plan.md §Anchors)
  // s13-11 lists-on
  '/settings/lists': 'personal',

  // Sprint 14 (docs/autonomous/sprint-14/plan.md §Anchors)
  // s14-05 doctrine-ledger
  '/strategies/profile/xp': 'personal', // a member's own XP breakdown, behind sign-in

  // s14-06 puzzle-reports
  '/admin/daily-puzzles': 'admin',

  '/account/connect': 'personal', // the account-merge step after a new sign-in; needs a session
  '/settings': 'personal',
  '/settings/appearance': 'personal',
  '/settings/cloud-saves': 'personal',
  '/settings/content': 'personal',
  '/settings/keyboard': 'personal',
  '/settings/layout': 'personal',
  '/settings/notifications': 'personal',
  '/settings/privacy': 'personal',
  '/settings/profile': 'personal',
  '/settings/security': 'personal',
  '/settings/themes': 'personal',
  '/create/builds/manage': 'personal',
  // P09 calendar: private scheduling tools, each page carries a `noindex` meta tag.
  '/hunt': 'noindex', // P18 Z2: per-member hunt progress
  '/translate': 'noindex', // P18 Y4: signed-in contribution tool
  '/advent': 'noindex', // the viewer's own doors (P11 G2)
  '/marathon': 'noindex', // P21 F15: a member's own watch lists
  '/exchange': 'noindex', // gift and mixtape exchanges: the viewer's own list and the new-exchange form
  '/when': 'noindex', // availability polls: a member's own list and the new-poll form
  '/office-hours': 'noindex', // a member's own office-hours settings and bookings
  '/create/builds/submit': 'auth-gated',
  '/user-builds/submit': 'redirect', // → /create/builds/submit, carrying ?edit= and ?forGame=
  '/rmhstudy/history': 'auth-gated', // focus history and weekly goal
  '/rmhstudy/planner': 'auth-gated', // P21 F4: exam planner
  '/v/new': 'auth-gated',
  '/login': 'noindex',
  // Where the reset email lands; useless without its one-time token.
  '/reset-password': 'noindex',
  // Opened by a game, with its request in the address.
  '/oauth/consent': 'noindex',
  // The page to type the code of somebody's world.
  '/join': 'noindex',
  '/im/join': 'redirect', // → /join
  '/rmhcode/auth': 'auth-gated',
  // X8 — the Discord Activity gateway. It only functions inside a Discord
  // client (it reads the Activity SDK handshake), so a crawler that indexed it
  // would be advertising a page that renders nothing anywhere else.
  '/discord': 'noindex',

  // ── admin ──
  '/admin': 'admin',
  '/admin/albums': 'admin',
  '/admin/email': 'admin',
  '/admin/reading': 'admin',
  '/admin/analytics': 'admin',
  '/admin/performance': 'admin',
  '/admin/deepseek': 'admin',
  '/admin/medschools': 'admin',
  '/admin/census': 'admin',
  '/admin/alarms': 'admin',
  '/admin/industrial-messiah': 'admin',
  '/admin/insights': 'admin',
  '/admin/appeals': 'admin',
  '/admin/audit': 'admin',
  '/admin/flags': 'admin',
  '/admin/safety': 'admin',
  '/admin/blog': 'admin',
  '/admin/blog/new': 'admin',
  '/admin/economy': 'admin',
  '/admin/market': 'admin',
  '/admin/emoji-packs': 'admin',
  '/admin/delight': 'admin',
  '/admin/bots': 'admin',
  '/admin/canvas': 'admin', // P19 Z5/X3
  '/admin/studio-challenges': 'admin', // P23 F12
  '/admin/library': 'admin',
  '/admin/patch-notes': 'admin',
  '/admin/release-notes': 'admin',
  '/admin/predictions': 'admin',
  '/admin/qotd': 'admin',
  '/admin/redemptions': 'admin',
  '/admin/reports': 'admin',
  '/admin/rideshare': 'admin',
  '/admin/security-reports': 'admin',
  '/admin/slice-it': 'admin',
  '/admin/slice-it-content': 'admin',
  '/admin/user-builds': 'admin',
  '/admin/users': 'admin',

  // Sprint 05 admin pages (docs/autonomous/sprint-05/plan.md §Anchors)
  // s05-02 admin-jobs
  '/admin/jobs': 'admin',

  // s05-03 admin-outbox
  '/admin/outbox': 'admin',

  // s05-10 admin-lookup
  '/admin/lookup': 'admin',

  // Sprint 06 admin pages (docs/autonomous/sprint-06/plan.md §Anchors)
  // s06-05 feedback-inbox
  '/admin/feedback': 'admin',

  // ── redirects ──
  // A sitemap entry that redirects is an indexing error in Search Console, and
  // `/user-builds` → `/builds` → `/create?tab=games` was two errors for one
  // URL. `/blog` and `/user-builds` were both in the old sitemap.
  //
  // The rest of this block is the trap that made the old list wrong in the
  // first place: these read like destinations — they have nav entries, they
  // have names people use — but each is a `beforeLoad` redirect into a tab of
  // another page. Nothing about the route file's name says so.
  '/psychology': 'redirect', // → /rmh-research/psychology
  '/rmh-research/credits': 'redirect', // → /rmh-research/sources#credits
  '/rmh-research/archive': 'redirect', // → /rmh-research/search (the fictional archive was retired in the 2026-12 bench redesign)
  '/search': 'redirect', // → /explore (the two pages were merged)
  '/rmh-pmc/intelligence': 'redirect', // → /rmh-pmc/capabilities/intelligence
  '/rmh-pmc/operators': 'redirect', // → /rmh-pmc/careers (the 2026-12 redesign)
  '/rmh-pmc/newsroom': 'redirect', // → /rmh-pmc/operations (the page was renamed)
  '/rmh-capital/strategy': 'redirect', // → /rmh-capital/platform (Strategy became Our platform, 2026-12)
  '/rmh-capital/governance': 'redirect', // → /rmh-capital/team (Governance became Team, 2026-12)
  '/services/fashion': 'redirect', // → /rmh-fashion (RMH Fashion's own site, the 2026-12 rebuild)
  '/services/rebar-rutabaga': 'redirect', // → /rebar-rutabaga (the 2026-12 banquet site)
  // Admin-gated: signed-in non-admins are redirected to /rmhladder.
  '/rmhladder/companies': 'admin',

  // ── public but not for the index ──
  // Unlisted while the game is in development. `buildSitemapEntries` already
  // skips `unlisted` catalog entries, so this is only here to satisfy the
  // coverage gate — and it comes out, with the `unlisted` flag, in the commit
  // that makes the game playable.
  '/offline': 'noindex', // the service worker's offline shell
  '/discord/lights-out': 'noindex', // Discord Activity surface, minimal head
  '/discord/rmhbox': 'noindex',
  '/rmh-internal-affairs': 'noindex', // internal microsite
  // Signed-in only and deliberately unsearchable (licensing): also disallowed in
  // robots.txt and `noindex, nofollow` in its head.
  '/balatro': 'auth-gated',
  // A page about one named person, linked from their profile. It is meant to be
  // found by people who already know them, not by a search for their name.
  '/sohumbum': 'noindex',
  // The same person's live activity dossier. Same reasoning, and one more: it
  // reports on a real account's behaviour, so it is meant to be shared with a
  // link rather than surfaced by searching their name. Its OG card is public
  // (a paste should unfurl) — unfurling and indexing are different questions.
  '/sohumtracker': 'noindex',

  // ── ephemeral realtime rooms ──
  '/altair/multiplayer': 'ephemeral',
  '/rmhtype/multiplayer': 'ephemeral',
  '/tf2/hud-editor/editor': 'noindex', // the workspace itself; its content is the viewer's own HUD
  '/tf2/hud-editor/mine': 'personal', // a member's own HUDs and local drafts
  '/tf2/loadout/mine': 'personal', // a member's own saved loadouts
  '/rmhtype/solo': 'duplicate', // same content as `/rmhtype`
  '/rmhtype/progress': 'auth-gated', // the member's own typing history, behind the RMHType sign-in
  '/rmhtype/lessons': 'auth-gated', // the touch-typing course index, behind the RMHType sign-in
  '/rmhtype/daily': 'auth-gated', // today's shared passage and board, behind the RMHType sign-in

  // ── strategies: an in-game meta layer, all of it behind a save ──
  '/strategies/incidents': 'auth-gated',
  '/strategies/profile': 'personal',
  '/strategies/profile/reputation': 'personal',
  '/strategies/profile/settings': 'personal',
  '/strategies/puzzles': 'auth-gated',
  '/strategies/puzzles/archive': 'auth-gated',
  '/strategies/puzzles/leaderboard': 'auth-gated',
  '/strategies/safehouse': 'auth-gated',
  '/strategies/safehouse/drops': 'auth-gated',
  '/strategies/safehouse/recruit': 'auth-gated',
  '/strategies/sahur': 'noindex',

  // ── daily puzzles: the hub `/daily` is listed via the catalog, the
  //     individual puzzles rotate their content every day ──
  '/daily/alibi': 'duplicate',
  '/daily/chainlink': 'duplicate',
  '/daily/impostor': 'duplicate',
  '/daily/lights-out': 'duplicate',
  '/daily/outcast': 'duplicate',
  '/daily/globeset': 'duplicate',
  '/daily/spectrum': 'duplicate',
};

/**
 * The child sitemaps `/sitemap.xml` can point at.
 *
 * Declared here rather than inferred from `SITEMAP_SECTIONS` so the names are
 * reachable without importing the server module (and with it the database, and with
 * that a `DATABASE_URL`) — which is what lets the coverage test check the
 * wiring at all. `lib/sitemap.server.ts` implements exactly this set, and the
 * test asserts the two halves agree.
 */
export const SITEMAP_SECTION_NAMES = [
  'pages',
  'content',
  'builds',
  'users',
  'posts',
  'community',
  'homes',
  'jobs',
  'medschools',
] as const;

export type SitemapSectionName = (typeof SITEMAP_SECTION_NAMES)[number];

/**
 * Parameterised routes, and which sitemap section supplies their URLs.
 *
 * A value of `null` means the route is dynamic but deliberately unlisted — the
 * reason is in the comment. Anything else names a section in
 * `SITEMAP_SECTIONS` (`lib/sitemap.server.ts`), and the coverage test asserts
 * that section actually exists.
 */
export const DYNAMIC_ROUTES: Record<string, SitemapSectionName | null> = {
  '/blog/$slug': 'content',
  '/news/$slug': 'content',
  '/library/$slug': 'content',
  '/library/albums/$albumId': 'content',
  '/games/$gameId': 'pages', // from the catalog, not the DB
  '/games/store/$gameId': 'pages', // one title's store page, from the catalog, not the DB
  '/rmh-research/fields/$fieldId': 'pages', // the 26 OpenAlex fields (lib/rmh-research/sitemap.ts), not the DB
  '/deadlock/player/$accountId': null, // any Deadlock account, read live from the community API; too many to list
  '/deadlock/match/$matchId': null, // any Deadlock match, read live; too many to list
  '/deadlock/heroes/$heroId': null, // one page per hero, linked from /deadlock/heroes; the roster changes with patches
  '/deadlock/b/$slug': null, // a member's build; public ones are listed on /deadlock/builds, the rest are private or shared by link
  '/rmh-research/authors/$authorId': null, // any of OpenAlex's ~100M author records, looked up live; too many to list
  '/rmh-research/authors/$authorId/works': null, // one researcher's papers, looked up live for any OpenAlex author; noindex, too many to list
  '/rmh-research/paper/$paperId': null, // any of OpenAlex's ~250M works, looked up live; too many to list
  '/rmh-research/paper/doi/$': null, // a paper OpenAlex does not hold, by its DOI (Crossref, DataCite); looked up live
  '/rmh-research/read/$paperId': null, // the reader for any of those works; noindex, canonical to its paper page
  '/rmh-pmc/capabilities/$id': 'pages', // the five umbrellas, from UMBRELLA_IDS (lib/rmh-pmc/sitemap.ts)
  '/deeplink/$page': 'pages', // RMH Deeplink's single pages, from DEEPLINK_PAGES (lib/deeplink/sitemap.ts)
  '/deeplink/capabilities/$id': 'pages', // its six capabilities, from CAPABILITY_IDS
  '/deeplink/atlas/$region': 'pages', // its eight atlas plates, from REGION_IDS
  '/rebar-rutabaga/menu/$course': 'pages', // the nine courses, from COURSE_IDS (lib/rebar-rutabaga/course-ids.ts)
  '/elections/$section': 'pages', // the RMH Elections sub-pages, from ELECTION_SECTIONS (lib/elections/sitemap.ts)
  '/rmh-fashion/collections/$id': 'pages', // the four collections, from COLLECTION_IDS (lib/fashion/sitemap.ts)
  '/rmh-cars/models/$model': 'pages', // the seven bodies, from MODEL_SLUGS (lib/rmh-cars/sitemap.ts)
  '/rmh-cars/$page': 'pages', // the five editorial pages, from PAGE_SLUGS (lib/rmh-cars/sitemap.ts)
  '/rmh-pmc/newsroom/$slug': null, // a PMC-styled copy of a blog post; its canonical is /blog/$slug, which the content section lists
  '/rmh-capital/businesses/$id': 'pages', // the six businesses, from BUSINESS_IDS (lib/rmh-capital/sitemap.ts)
  '/rmh-capital/deals/$id': 'pages', // the transactions, from DEAL_IDS
  '/rmh-capital/careers/apply/$track': 'pages', // the two application pages, from APPLY_TRACKS
  '/rmh-capital/insights/$slug': 'pages', // the letters and insights, from INSIGHT_SLUGS
  '/rmh-datacenter/facilities/$campus': 'pages', // the six campuses, from CAMPUS_IDS (lib/datacenter/sitemap.ts)
  '/adaptive-intelligence/models/$model': 'pages', // the five neuron models, from MODEL_IDS (lib/adaptive-intelligence/sitemap.ts)
  '/adaptive-intelligence/simulations/$simulation': 'pages', // the five studies, from SIMULATION_IDS
  '/games/$gameId/guides/$guideId': 'content',
  '/games/profile/$id': null, // a second, noindex view of /u/$userid
  '/games/hub/$gameId': null, // per-title discussions; the game page and guides stay the indexed ones
  '/games/market/$gameId/$cardIndex': null, // per-card market page; noindex
  '/games/hub/$gameId/t/$threadId': null, // user-generated discussions; noindex
  '/games/trades/new/$id': null, // a signed-in composer
  '/games/groups/$slug': null, // redirects to `/c/{slug}`
  '/builds/$slug': 'pages', // curated builds mirror the catalog; member builds are emitted by the `builds` section
  '/user-builds/$slug': null, // redirect → /builds/$slug (the one build detail page since 2026-11-19)
  '/v/$slug': 'builds',
  '/u/$userid': 'users',
  '/u/$userid/post/$postid': 'posts',
  '/c/$slug': 'community',
  '/c/$slug/invite/$code': null, // private-community invite: a capability URL, never listed (the page sets noindex, nofollow)

  // Sprint 06
  // s06-09 group-invites
  '/groups/join/$code': null, // a group-chat invite: a capability URL, never listed
  '/personas/$id': 'community',
  '/study/$deckId': 'community',
  '/study/$deckId/edit': null, // personal: the owner's editor
  '/study/$deckId/practice': null, // personal: a practice-test session, noindex
  '/tournaments/$id': 'community',
  '/jams/$slug': 'community',
  '/homes/listing/$id': 'homes',
  '/rmhladder/jobs/$jobId': 'jobs',
  '/rmhladder/$page': 'pages', // the three front pages, from FRONT_PAGES (lib/rmhladder/sitemap.ts); any other slug is a 404
  '/med/$slug': 'medschools',

  // Slice It's two public per-entity pages (L15, X12). Dynamic and deliberately
  // unlisted rather than sectioned: both are unbounded in the library's own
  // data (every artist tag anyone ever typed; every player who set a score) and
  // neither has a `SITEMAP_SECTIONS` supplier. They are reachable by crawl from
  // `/games/slice-it` and the leaderboards, which is the right amount of
  // discoverability for them.
  '/slice-it/artist/$key': null,
  '/slice-it/player/$handle': null,
  // C1 — the chart editor. Auth-gated, and a chart's public surface is
  // `/games/slice-it` and the song's page, not its editing view.
  '/slice-it/edit/$songId': null,
  // Member-run webrings: no sitemap shard enumerates them yet.
  '/rings/$slug': null,
  // P09 calendar: a poll is a private link between the people it was sent to, and an
  // office-hours page is a booking form — both `noindex`.
  '/marathon/$shareId': null, // P21 F15: a shared watch list, noindex
  '/exchange/$id': null, // an exchange is a private link between its members, noindex
  '/when/$id': null,
  '/office-hours/$userId': null,

  // Dynamic and deliberately unlisted.
  '/rmh-internal-affairs/$page': null, // internal microsite
  '/embed/post/$id': null, // iframe embed of a post that IS listed
  '/embed/replay/$id': null,
  '/replays/$id': null, // a match replay; the payload is a binary trace
  '/moments/$id': null, // short-lived, expires
  '/rmexchange/trade/$id': null, // a shared trade card; reached from its post, the OG card does the work
  '/profile/$id': null, // legacy alias of `/u/$userid`
  '/store/$userid': null, // mirrors the profile; would duplicate it
  '/thread/$rootId': null, // canonicalised to `/u/{handle}/post/{id}`
  '/feeds/$id': null, // a member-defined feed; `noindex, follow`, reached from /feeds
  '/tools/bingo/$id': null, // one member's bingo set; `noindex, follow`, reached from /tools/bingo or its link
  '/series/$id': null, // one author's post series; `noindex, follow`, reached from the posts that belong to it
  '/sohumbum2/$date': null, // redirects to `/sohumtracker/{date}`
  // One day of the activity dossier. Unbounded (a new one every day) and
  // `noindex` like its parent — it exists to be pasted into a chat, where the
  // OG card does the work, not to be crawled.
  '/sohumtracker/$date': null,
  // …and the week and month it belongs to, for the same reason.
  '/sohumtracker/week/$week': null,
  '/sohumtracker/month/$month': null,
  '/tag/$tag': null, // unbounded tag space; crawlable via posts, not listed
  '/groups/$id': null, // membership-scoped
  '/spaces/$id': null, // live audio room, gone when it ends
  '/join/$code': null, // an invite to a game world: whoever has the link may ask to enter
  '/im/join/$code': null, // redirects to `/join/{code}`
  '/controller/$code': null, // a phone pad paired to one live game screen
  '/connections/u/$id': null, // member-made grids: unbounded user content, reached from /connections
  '/wager/$id': null, // settles and becomes stale within a day
  '/lists/$id': null, // personal
  '/messages/$conversationId': null, // personal
  '/admin/albums/$id': null,
  '/news/stories/$slug': null, // curated story timelines, linked from each member article
  '/admin/blog/$slug/edit': null,
  '/altair/multiplayer/$lobbyId': null, // ephemeral lobby
  '/rmhbox/$lobbyId': null,
  '/rmhbox/minigames/$minigameId/history': null,
  '/rmhmusic/lesson/$lessonId': null, // personal learning progress, behind auth
  '/rmhmusic/songs/$songId/edit': null, // the score editor for the learner's own song, behind auth
  '/rmhmusic/songs/$songId': null, // a song to play, with the learner's own scores, behind auth
  '/rmhmusic/r/$token': null, // a shared result: a capability link, noindex, never listed (it unfurls through its own card)
  '/rmhstudy/$roomId': null,
  '/rmhtube/$roomId': null,
  '/rmhtype/$roomId': null,
  '/rmhtype/lessons/$lessonId': null, // one lesson run (or the worst-keys drill): the curriculum is fixed, behind the sign-in
  '/tf2/hud-editor/h/$slug': null, // one HUD; listed through the workshop, not enumerated here
  '/tf2/hud-editor/s/$token': null, // private share link (noindex)
  '/tf2/loadout/l/$slug': null, // one loadout; listed through the workshop, not enumerated here
  '/strategies/puzzles/$mode': null,
  '/ref/$code': null, // referral link; redirects and is noindex
  // Sprint 03 (docs/autonomous/sprint-03/plan.md §Anchors)
  // s03-01 music-history

  // s03-02 daily-stats

  // s03-09 watch-parties
  '/rmhtube/party/$roomId': null, // one party, behind the RMHTube sign-in; reached by its link

  // s03-10 game-updates
  '/games/$gameId/updates': 'pages', // each game's patch notes, from the catalog (see catalogRoutes), not the DB

  // s03-17 ladder-offers

  // s03-18 ladder-insights

  // Sprint 04 (docs/autonomous/sprint-04/plan.md §Anchors)
  // s04-05 build-insights
  '/create/builds/$slug/insights': null,

  // s04-12 rmhbox-stats
  '/rmhbox/players/$userId': null, // a member's record, shown per their game-activity privacy; only a public one is indexable

  // Sprint 09 (docs/autonomous/sprint-09/plan.md §Anchors)
  // s09-04 community-wiki
  '/c/$slug/wiki': 'content', // a public community's wiki list: reached from its pages, which the content section lists
  '/c/$slug/wiki/$page': 'content', // each public wiki page (lib/sitemap.server.ts)

  // s09-05 guide-history
  '/games/$gameId/guides/$guideId/history': null, // a guide's edit history: its author's (and admins') only, never indexed

  // Sprint 10 (docs/autonomous/sprint-10/plan.md §Anchors)
  // s10-09 build-issues
  // (/builds/$slug/issues, 'content')
  '/builds/$slug/issues': null, // reached from the build page; unlisted builds' issues are link-only, and public ones are not indexed yet

  // Sprint 11 (docs/autonomous/sprint-11/plan.md §Anchors)
  // s11-05 lights-out-maker
  // (/lights-out/b/$id, null)
  '/lights-out/b/$id': null, // member-made boards: unbounded user content, reached from /lights-out/boards

  // s11-09 read-alongs
  '/c/$slug/read/$id': null, // one community's read-along: a private community's is for its members, and the page is reached from the community
};

// ──────────────────────────── XML rendering ────────────────────────────

export function xmlEscape(value: string): string {
  return value.replace(
    /[<>&'"]/g,
    (c) =>
      ({
        '<': '&lt;',
        '>': '&gt;',
        '&': '&amp;',
        "'": '&apos;',
        '"': '&quot;',
      })[c]!,
  );
}

function isoDate(value: Date | string): string {
  return value instanceof Date ? value.toISOString() : value;
}

export const URLSET_OPEN =
  '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n';
export const URLSET_CLOSE = '\n</urlset>\n';

/** One `<url>` element. Shared by the string and the streaming renderer so they cannot drift. */
export function renderUrlEntry(entry: SitemapEntry, origin: string): string {
  const parts = [`    <loc>${xmlEscape(origin + entry.loc)}</loc>`];
  if (entry.lastmod) parts.push(`    <lastmod>${isoDate(entry.lastmod)}</lastmod>`);
  if (entry.changefreq) parts.push(`    <changefreq>${entry.changefreq}</changefreq>`);
  if (entry.priority !== undefined) {
    parts.push(`    <priority>${entry.priority.toFixed(1)}</priority>`);
  }
  for (const { hreflang, href } of entry.alternates ?? []) {
    parts.push(`    <xhtml:link rel="alternate" hreflang="${hreflang}" href="${xmlEscape(href)}"/>`);
  }
  return `  <url>\n${parts.join('\n')}\n  </url>`;
}

/** Render a `<urlset>`. `origin` is the absolute site root, no trailing slash. */
export function renderUrlset(entries: SitemapEntry[], origin: string): string {
  return URLSET_OPEN + entries.map((e) => renderUrlEntry(e, origin)).join('\n') + URLSET_CLOSE;
}

/** Render a `<sitemapindex>` pointing at child sitemaps. */
export function renderSitemapIndex(paths: string[], origin: string, lastmod: Date): string {
  const body = paths
    .map(
      (p) =>
        `  <sitemap>\n    <loc>${xmlEscape(origin + p)}</loc>\n    <lastmod>${lastmod.toISOString()}</lastmod>\n  </sitemap>`,
    )
    .join('\n');
  return `<?xml version="1.0" encoding="UTF-8"?>\n<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${body}\n</sitemapindex>\n`;
}

/** `/sitemaps/users-2.xml` → `{ section: 'users', chunk: 2 }`. */
export function parseChunkName(name: string): {
  section: string;
  chunk: number;
} | null {
  const match = /^([a-z]+)(?:-(\d+))?\.xml$/.exec(name);
  if (!match) return null;
  const chunk = match[2] ? Number(match[2]) : 1;
  if (!Number.isInteger(chunk) || chunk < 1 || chunk > 1000) return null;
  return {
    section: match[1],
    chunk,
  };
}

/** The inverse: `('users', 2)` → `/sitemaps/users-2.xml`. */
export function chunkPath(section: string, chunk: number): string {
  return `/sitemaps/${section}${chunk > 1 ? `-${chunk}` : ''}.xml`;
}
