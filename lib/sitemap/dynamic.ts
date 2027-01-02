/**
 * The child sitemaps, and which one supplies the URLs of each parameterised route.
 */
import { games } from '@/lib/catalog';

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
