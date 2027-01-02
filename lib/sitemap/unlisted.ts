/**
 * Static routes that are not in the sitemap, each with its reason.
 */
import { games } from '@/lib/catalog';

// ─────────────────────── deliberately not indexed ───────────────────────

/**
 * Why a route is absent from the sitemap. The reason is not decoration — the
 * coverage test prints it, so whoever trips the gate can tell at a glance
 * whether their new route belongs in `STATIC_ROUTES` or here.
 */
type ExclusionReason =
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
