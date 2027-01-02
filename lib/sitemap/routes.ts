/**
 * The pages the sitemap lists: every indexed static route, and the catalog's.
 */
import { isOffSite } from '@/lib/games/library';
import { currentCycle } from '@/lib/elections/calendar';
import { isFeedWindow } from '@/lib/elections/feed';
import { games, apps } from '@/lib/catalog';
import { TOOLS } from '@/lib/toolbox/catalog';
import { alternatesFor, localizedPageOf, type Alternate } from '@/lib/i18n/localized-paths';
import { URL_LOCALES, withUrlLocale } from '@/lib/i18n/url-locale';
import { VERTICALS, verticalPriority } from '@/lib/verticals';

/** One `<url>` in a sitemap. */
export interface SitemapEntry {
  loc: string;
  lastmod?: Date | string;
  changefreq?: 'always' | 'hourly' | 'daily' | 'weekly' | 'monthly' | 'yearly' | 'never';
  priority?: number;
  /** Every language version of the page, itself included, as `hreflang` links (docs/translations.md). */
  alternates?: Alternate[];
}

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
