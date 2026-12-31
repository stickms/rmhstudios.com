// ─────────────────────────────────────────────────────────────────────────────
// Which pages the FOUC audit covers — derived, never hand-listed.
//
// The one thing a FOUC audit cannot afford is a hand-maintained route list. The
// same lesson `vitest.config.ts` records about test discovery applies with more
// force here: a page missing from the list is a page nobody ever checked, and
// the list reads as coverage either way. So the route set is PARSED out of
// `app/routeTree.gen.ts` — the file TanStack Router regenerates on every dev
// run and every build — and every entry in it must be either audited or
// explicitly, reasonedly excluded. `lib/__tests__/fouc-contract.test.ts` fails
// when something falls through that dichotomy.
// ─────────────────────────────────────────────────────────────────────────────

import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
export const REPO_ROOT = resolve(HERE, '../..');
const ROUTE_TREE = join(REPO_ROOT, 'app/routeTree.gen.ts');

/**
 * Concrete parameters for every parameterised route.
 *
 * A FOUC audit of `/u/$handle` has to request SOME handle, and the honest thing
 * is to say which and what that buys. Each entry carries:
 *
 * - `path`   — the URL to request, or `null` to skip the route entirely.
 * - `fidelity`
 *     `'content'` — the fixture resolves to a real record, so the audit sees the
 *                   page's loaded state.
 *     `'shell'`   — the fixture deliberately does not resolve; the route renders
 *                   its not-found / empty branch. Still a real page with a real
 *                   first paint, and the root-level detectors (ground, theme
 *                   class, direction, font) are exactly as meaningful there —
 *                   what it does NOT exercise is the content-level styling of a
 *                   populated page.
 * - `why`    — why that is the right fixture, or why the route is skipped.
 *
 * `'shell'` is the honest default for a route whose record would need seeded
 * data: a seeded fixture that silently stopped resolving would quietly downgrade
 * to the same thing while still claiming `'content'`.
 */
export const DYNAMIC_ROUTE_FIXTURES = {
  '/deadlock/player/$accountId': {
    path: '/deadlock/player/1',
    fidelity: 'shell',
    why: 'Account 1 has no Deadlock games, and the live read goes to the community API, which the audit does not reach, so it paints the tracker frame and the player error state.',
  },
  '/deadlock/match/$matchId': {
    path: '/deadlock/match/1',
    fidelity: 'shell',
    why: 'Match 1 does not exist and the board is read from the community API, which the audit does not reach, so it paints the tracker frame and the not-found state.',
  },
  '/deadlock/heroes/$heroId': {
    path: '/deadlock/heroes/15',
    fidelity: 'shell',
    why: 'Hero figures are read from the community API, which the audit does not reach, so it paints the tracker frame, the filters and the loading or error state.',
  },
  '/deadlock/b/$slug': {
    path: '/deadlock/b/zzzzzzzzzz',
    fidelity: 'shell',
    why: 'Member builds need seeded data; a slug no build has paints the tracker frame and the build not-found state.',
  },
  '/rmh-research/fields/$fieldId': {
    path: '/rmh-research/fields/medicine',
    fidelity: 'shell',
    why: 'The field head (name, code, domain band) is checked-in data; its ledger reads OpenAlex, which the audit does not reach, so it paints the band and the source-error row.',
  },
  '/rmh-research/authors/$authorId': {
    path: '/rmh-research/authors/A5067184382',
    fidelity: 'shell',
    why: 'A real OpenAlex author id (Jennifer Doudna). The profile comes from OpenAlex, which the audit does not reach, so it paints the bench shell and the source-error state.',
  },
  '/rmh-research/authors/$authorId/works': {
    path: '/rmh-research/authors/A5067184382/works',
    fidelity: 'shell',
    why: 'The same real OpenAlex author id. The list of papers comes from OpenAlex, which the audit does not reach, so it paints the place sheet and the source-error state.',
  },
  '/rmh-research/paper/$paperId': {
    path: '/rmh-research/paper/W2919115771',
    fidelity: 'shell',
    why: 'A real OpenAlex work id ("Deep learning", 2015). The paper comes from OpenAlex, which the audit does not reach, so it paints the bench shell and the source-error state.',
  },
  '/rmh-research/paper/doi/$': {
    path: '/rmh-research/paper/doi/10.1038/nature14539',
    fidelity: 'shell',
    why: 'The same paper by its DOI, slashes kept in the path. The record comes from the open indexes, which the audit does not reach, so it paints the bench shell and the source-error state.',
  },
  '/rmh-research/read/$paperId': {
    path: '/rmh-research/read/W2919115771',
    fidelity: 'shell',
    why: 'The reader for the same real OpenAlex work. The PDF is fetched from the paper\'s open-access host, which the audit does not reach, so it paints the bench shell, the head and the no-copy state.',
  },
  '/marathon/$shareId': {
    path: '/marathon/fouc-audit',
    fidelity: 'shell',
    why: 'An unknown share id renders the "link is not valid" state inside the same PageLayout shell.',
  },
  '/exchange/$id': {
    path: '/exchange/fouc-audit',
    fidelity: 'shell',
    why: 'A signed-out run renders the sign-in prompt inside the same PageLayout shell; the body needs a session and a seeded exchange.',
  },
  '/when/$id': {
    path: '/when/fouc-audit',
    fidelity: 'shell',
    why: 'A signed-out run renders the sign-in prompt inside the same PageLayout shell; a poll body needs a session and a seeded poll.',
  },
  '/office-hours/$userId': {
    path: '/office-hours/fouc-audit',
    fidelity: 'shell',
    why: 'A non-existent host renders the "no office hours" empty state inside the same PageLayout shell.',
  },
  '/rings/$slug': {
    path: '/rings/fouc-audit',
    fidelity: 'shell',
    why: 'A non-existent ring renders the not-found state inside the same PageLayout shell; the ring body loads client-side.',
  },
  '/admin/albums/$id': {
    path: null,
    fidelity: 'shell',
    why: 'admin-only; `auth: admin` redirects a signed-out audit run before any paint of its own.',
  },
  '/admin/blog/$slug/edit': { path: null, fidelity: 'shell', why: 'admin-only, as above.' },
  '/altair/multiplayer/$lobbyId': {
    path: '/altair/multiplayer/fouc-audit',
    fidelity: 'shell',
    why: 'A non-existent lobby renders the join/error state — same full-screen game chrome, no socket needed.',
  },
  '/blog/$slug': {
    path: '/blog/fouc-audit-no-such-post',
    fidelity: 'shell',
    why: 'Not-found branch of the blog article shell.',
  },
  '/builds/$slug': {
    path: '/builds/fouc-audit-no-such-build',
    fidelity: 'shell',
    why: 'Not-found branch of the build detail page.',
  },
  '/med/$slug': {
    path: '/med/fouc-audit-no-such-school',
    fidelity: 'shell',
    why: 'Not-found branch of the school page (an unknown slug is a 404 from the loader).',
  },
  '/builds/$slug/issues': {
    path: '/builds/fouc-audit-no-such-build/issues',
    fidelity: 'shell',
    why: "Not-found branch of a build's issue list (s10-09).",
  },
  '/create/builds/$slug/insights': {
    path: '/create/builds/fouc-audit-no-such-build/insights',
    fidelity: 'shell',
    why: 'Owner-only insights for an unknown build: the page frame with its signed-out or not-found branch.',
  },
  '/tf2/loadout/l/$slug': {
    path: '/tf2/loadout/l/fouc-audit-no-such-loadout',
    fidelity: 'shell',
    why: 'Not-found branch of a loadout page: the same app header and not-found state as any unknown slug.',
  },
  '/tf2/hud-editor/h/$slug': {
    path: '/tf2/hud-editor/h/fouc-audit-no-such-hud',
    fidelity: 'shell',
    why: 'Not-found branch of a HUD page: the same app header and not-found state as any unknown slug.',
  },
  '/tf2/hud-editor/s/$token': {
    path: '/tf2/hud-editor/s/fouc-audit-no-such-token',
    fidelity: 'shell',
    why: 'Not-found branch of a share link: the same app header and not-found state as any unknown token.',
  },
  '/c/$slug': {
    path: '/c/fouc-audit-no-such-community',
    fidelity: 'shell',
    why: 'Not-found branch of a community page.',
  },
  '/c/$slug/invite/$code': {
    path: '/c/fouc-audit-no-such-community/invite/fouc-audit-no-such-code',
    fidelity: 'shell',
    why: 'Invalid-invite branch of the community invite page (the same generic state every bad code renders).',
  },
  '/c/$slug/wiki/': {
    path: '/c/fouc-audit-no-such-community/wiki',
    fidelity: 'shell',
    why: 'Not-found branch of a community wiki list (Sprint 09 feature 04).',
  },
  '/c/$slug/wiki/$page': {
    path: '/c/fouc-audit-no-such-community/wiki/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a community wiki page.',
  },
  '/c/$slug/read/$id': {
    path: '/c/fouc-audit-no-such-community/read/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a community read-along (Sprint 11 feature 05): the loader 404s for an unknown id.',
  },
  '/embed/post/$id': {
    path: '/embed/post/fouc-audit',
    fidelity: 'shell',
    why: 'The oEmbed iframe shell; deliberately chrome-less, and it has its own first paint to protect.',
  },
  '/embed/replay/$id': {
    path: '/embed/replay/fouc-audit',
    fidelity: 'shell',
    why: 'As above, for a replay embed.',
  },
  '/lights-out/b/$id': {
    path: '/lights-out/b/fouc-audit-no-such-board',
    fidelity: 'shell',
    why: 'Unknown member-made board (Sprint 11): the page shell with the board-not-found state, fetched client-side.',
  },
  '/games/$gameId': {
    path: '/games/hearthworks',
    fidelity: 'content',
    why: 'A catalog id from `lib/games.ts`, so the detail page renders fully populated.',
  },
  '/games/$gameId/guides/$guideId': {
    path: '/games/hearthworks/guides/fouc-audit',
    fidelity: 'shell',
    why: 'Real game, absent guide — the guide shell with its not-found branch.',
  },
  '/games/$gameId/guides/$guideId/history': {
    path: '/games/hearthworks/guides/fouc-audit/history',
    fidelity: 'shell',
    why: 'Real game, absent guide — the guide history shell with its not-found branch (Sprint 09 feature 05).',
  },
  '/games/$gameId/updates': {
    path: '/games/hearthworks/updates',
    fidelity: 'content',
    why: 'A catalog id, so the changelog renders with its real notes (or its empty state).',
  },
  '/games/profile/$id': {
    path: '/games/profile/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a Steam-style profile.',
  },
  '/games/market/$gameId/$cardIndex': {
    path: '/games/market/hearthworks/0',
    fidelity: 'content',
    why: 'A catalog id and a real card index, so the card page renders its empty market.',
  },
  '/games/store/$gameId': {
    path: '/games/store/hearthworks',
    fidelity: 'content',
    why: 'A catalog id, so the store page renders with its screenshots, copy and features.',
  },
  '/games/hub/$gameId/': {
    path: '/games/hub/hearthworks',
    fidelity: 'content',
    why: 'A catalog id, so the hub renders its empty-discussions state populated with the sidebar.',
  },
  '/games/hub/$gameId/t/$threadId': {
    path: '/games/hub/hearthworks/t/fouc-audit',
    fidelity: 'shell',
    why: 'Real game, absent thread: the not-found branch inside the shell.',
  },
  '/games/trades/new/$id': {
    path: '/games/trades/new/fouc-audit',
    fidelity: 'shell',
    why: 'Signed out it redirects to sign-in; the shell is the audited page.',
  },
  '/games/groups/$slug': {
    path: '/games/groups/fouc-audit',
    fidelity: 'shell',
    why: 'A 301 to `/c/$slug`; the audited paint is the community page it lands on.',
  },
  '/groups/join/$code': {
    path: '/groups/join/fouc-audit-no-such-code',
    fidelity: 'shell',
    why: 'Invalid-link branch of the group invite page (the same generic state every bad code renders).',
  },
  '/groups/$id': {
    path: '/groups/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a group page.',
  },
  '/homes/listing/$id': {
    path: '/homes/listing/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch; RMHHomes keeps the site theme, so the listing shell is site-tier.',
  },
  '/library/$slug': {
    path: '/library/fouc-audit-no-such-book',
    fidelity: 'shell',
    why: 'Not-found branch of the reader. Its route chunk still pulls `library.css` + `vibe.css`, which is the point.',
  },
  '/library/albums/$albumId': {
    path: '/library/albums/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of the album viewer.',
  },
  '/lists/$id': {
    path: '/lists/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a list page.',
  },
  '/messages/$conversationId': {
    path: null,
    fidelity: 'shell',
    why: 'Signed-in only; a signed-out run is redirected before it paints.',
  },
  '/moments/$id': {
    path: '/moments/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a moment page.',
  },
  '/news/$slug': {
    path: '/news/fouc-audit-no-such-item',
    fidelity: 'shell',
    why: 'Not-found branch of a news article.',
  },
  '/elections/$section': {
    path: '/elections/map',
    fidelity: 'full',
    why: 'The RMH Elections sub-pages are a checked-in list (lib/elections/site.ts); the live data is fetched by the client, so the page frame renders with no database.',
  },
  '/rmh-pmc/capabilities/$id': {
    path: '/rmh-pmc/capabilities/special-operations',
    fidelity: 'full',
    why: 'The five umbrellas are checked-in data (components/rmh-pmc/capabilities.ts), so the real page renders with no database.',
  },
  '/deeplink/$page': {
    path: '/deeplink/co-scientist',
    fidelity: 'full',
    why: 'RMH Deeplink pages are checked-in copy (lib/deeplink/site.ts); the co-scientist page also runs its simulation in the loader, with no database.',
  },
  '/deeplink/capabilities/$id': {
    path: '/deeplink/capabilities/decoder-design',
    fidelity: 'full',
    why: 'The six capabilities are checked-in data (components/deeplink/data/capabilities.ts).',
  },
  '/deeplink/atlas/$region': {
    path: '/deeplink/atlas/motor',
    fidelity: 'full',
    why: 'The eight atlas plates are checked-in data (components/deeplink/data/regions.ts).',
  },
  '/rmh-fashion/collections/$id': {
    path: '/rmh-fashion/collections/galerie-des-glaces',
    fidelity: 'full',
    why: 'The four collections are checked-in data (lib/fashion/collection-ids.ts), so the real page renders with no database.',
  },
  '/rebar-rutabaga/menu/$course': {
    path: '/rebar-rutabaga/menu/rutabaga-400',
    fidelity: 'full',
    why: 'The nine courses are checked-in data (lib/rebar-rutabaga/menu.ts), so the real page renders with no database.',
  },
  '/rmh-cars/models/$model': {
    path: '/rmh-cars/models/comfort',
    fidelity: 'full',
    why: 'The seven bodies are checked-in data (lib/rmh-cars/site.ts, lib/rideshare/cars.ts), so the real page renders with no database.',
  },
  '/rmh-cars/$page': {
    path: '/rmh-cars/fares',
    fidelity: 'full',
    why: 'The five editorial pages are checked-in copy and the live tariff constants, so the real page renders with no database.',
  },
  '/rmh-capital/businesses/$id': {
    path: '/rmh-capital/businesses/investment-banking',
    fidelity: 'full',
    why: 'The six businesses are checked-in data (components/rmh-capital/content/businesses.ts), so the real page renders with no database.',
  },
  '/rmh-capital/careers/apply/$track': {
    path: '/rmh-capital/careers/apply/students',
    fidelity: 'full',
    why: 'The two application pages are checked-in copy and a form that sends nothing (components/rmh-capital/ApplyPage.tsx), so the real page renders with no database.',
  },
  '/rmh-capital/deals/$id': {
    path: '/rmh-capital/deals/nvidiamd',
    fidelity: 'full',
    why: 'The transactions are checked-in data (components/rmh-capital/content/deals.ts).',
  },
  '/rmh-capital/insights/$slug': {
    path: '/rmh-capital/insights/letter-to-partners-2026',
    fidelity: 'full',
    why: 'The letters and insights are checked-in data (components/rmh-capital/content/insights.ts).',
  },
  '/rmh-pmc/newsroom/$slug': {
    path: '/rmh-pmc/newsroom/fouc-audit-no-such-statement',
    fidelity: 'shell',
    why: 'Not-found branch of a newsroom statement; a real one needs a seeded rmh-pmc blog post.',
  },
  '/adaptive-intelligence/models/$model': {
    path: '/adaptive-intelligence/models/lif',
    fidelity: 'full',
    why: 'The five neuron models are checked-in data (lib/adaptive-intelligence/models.ts), so the real page renders with no database.',
  },
  '/adaptive-intelligence/simulations/$simulation': {
    path: '/adaptive-intelligence/simulations/brunel-2000',
    fidelity: 'full',
    why: 'The five simulation studies are checked-in data (lib/adaptive-intelligence/simulations.ts), so the real page renders with no database.',
  },
  '/rmh-datacenter/facilities/$campus': {
    path: '/rmh-datacenter/facilities/ash-01',
    fidelity: 'full',
    why: 'The six campuses are checked-in data (lib/datacenter/campuses.ts), so the real page renders with no database.',
  },
  '/news/stories/$slug': {
    path: '/news/stories/fouc-audit-no-such-story',
    fidelity: 'shell',
    why: 'Not-found branch of a news story timeline.',
  },
  '/personas/$id': {
    path: '/personas/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a persona page.',
  },
  '/profile/$id': {
    path: '/profile/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of the legacy profile route.',
  },
  '/join/$code': {
    path: '/join/AAAA-AAAA',
    fidelity: 'shell',
    why: 'No world has this code: the page says so, in the same frame as an invite.',
  },
  '/ref/$code': {
    path: null,
    fidelity: 'shell',
    why: 'A tracking landing that stores an attribution code and redirects; no paint of its own, and it is on SPECULATION_EXCLUDED_PATHS for the same reason.',
  },
  '/replays/$id': {
    path: '/replays/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of the replay viewer.',
  },
  '/rmexchange/trade/$id': {
    path: '/rmexchange/trade/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a shared trade card: the loader 404s for an unknown share id.',
  },
  '/rmh-internal-affairs/$page': {
    path: null,
    fidelity: 'shell',
    why: 'Server route (`.ts`) serving a prebuilt static bundle, not a React page.',
  },
  '/rmhbox/$lobbyId': {
    path: '/rmhbox/FOUC',
    fidelity: 'shell',
    why: 'A non-existent room code renders the lobby-not-found state in RMHBox chrome.',
  },
  '/rmhbox/players/$userId': {
    path: '/rmhbox/players/fouc-audit',
    fidelity: 'shell',
    why: 'An unknown player: the RMHBox shell with the not-found state.',
  },
  '/rmhbox/minigames/$minigameId/history': {
    path: '/rmhbox/minigames/fouc-audit/history',
    fidelity: 'shell',
    why: 'Not-found branch of the minigame history page.',
  },
  '/rmhladder/$page': {
    path: '/rmhladder/how-it-works',
    fidelity: 'full',
    why: 'The front pages are checked-in copy (components/rmhladder/front), so the real page renders with no database.',
  },
  '/rmhladder/jobs/$jobId': {
    path: '/rmhladder/jobs/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch, inside the ladder\'s own engraved shell.',
  },
  '/rmhmusic/lesson/$lessonId': {
    path: '/rmhmusic/lesson/play-first-note',
    fidelity: 'shell',
    why: 'The first lesson; the app shell and lesson skeleton paint before the profile loads.',
  },
  '/rmhmusic/r/$token': {
    path: '/rmhmusic/r/fouc-audit',
    fidelity: 'shell',
    why: 'A token of the wrong shape renders the "no longer shared" page in the same notebook shell, signed out; a live link needs a seeded share.',
  },
  '/rmhmusic/songs/$songId/': {
    path: '/rmhmusic/songs/fouc-audit',
    fidelity: 'shell',
    why: 'A song id that is not in the songbook: the app shell paints with the loading skeleton, then the not-found notice; a real song needs a seeded account.',
  },
  '/rmhmusic/songs/$songId/edit': {
    path: '/rmhmusic/songs/fouc-audit/edit',
    fidelity: 'shell',
    why: 'As above, for the score editor: the app shell and loading skeleton paint, then the "cannot edit" notice.',
  },
  '/rmhstudy/$roomId': {
    path: '/rmhstudy/fouc-audit',
    fidelity: 'shell',
    why: 'As above, for RMHStudy.',
  },
  '/rmhtube/$roomId': {
    path: '/rmhtube/fouc-audit',
    fidelity: 'shell',
    why: 'As above, for RMHTube.',
  },
  '/rmhtube/party/$roomId': {
    path: '/rmhtube/party/FOUC00',
    fidelity: 'shell',
    why: 'Absent party code: the party page shell with its not-found branch.',
  },
  '/rmhtype/$roomId': {
    path: '/rmhtype/fouc-audit',
    fidelity: 'shell',
    why: 'As above, for RMHType.',
  },
  '/rmhtype/lessons/$lessonId': {
    path: '/rmhtype/lessons/fouc-audit',
    fidelity: 'shell',
    why: 'An unknown lesson renders the not-found branch inside the RMHType shell (sign-in gated).',
  },
  '/sitemaps/$name': {
    path: null,
    fidelity: 'shell',
    why: 'Server route emitting XML — there is no unstyled content to flash.',
  },
  '/slice-it/artist/$key': {
    path: '/slice-it/artist/fouc-audit',
    fidelity: 'shell',
    why: 'Slice It is the canonical light/dark app-tier page; its artist route is where a wrong pre-paint ground would show.',
  },
  '/slice-it/edit/$songId': {
    path: '/slice-it/edit/fouc-audit',
    fidelity: 'shell',
    why: 'As above, for the editor.',
  },
  '/slice-it/player/$handle': {
    path: '/slice-it/player/fouc-audit',
    fidelity: 'shell',
    why: 'As above, for a player card.',
  },
  '/sohumbum2/$date': {
    path: '/sohumbum2/2026-01-01',
    fidelity: 'shell',
    why: 'A well-formed date with no record behind it.',
  },
  '/feeds/$id': {
    path: '/feeds/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a custom feed page.',
  },
  '/tools/bingo/$id': {
    path: '/tools/bingo/fouc-audit',
    fidelity: 'shell',
    why: 'Unknown bingo set: the page shell with its cannot-open state, fetched client-side.',
  },
  '/series/$id': {
    path: '/series/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a post series page.',
  },
  '/sohumtracker/$date': {
    path: '/sohumtracker/2026-01-01',
    fidelity: 'shell',
    why: 'The dossier follows `prefers-color-scheme` with no toggle, so its pre-paint ground is the interesting part.',
  },
  '/sohumtracker/month/$month': {
    path: '/sohumtracker/month/2026-01',
    fidelity: 'shell',
    why: 'As above, month view.',
  },
  '/sohumtracker/week/$week': {
    path: '/sohumtracker/week/2026-W01',
    fidelity: 'shell',
    why: 'As above, week view.',
  },
  '/spaces/$id': {
    path: '/spaces/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a space page.',
  },
  '/store/$userid': {
    path: '/store/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a creator storefront. Pulls `storefront.css`, which is the reason it is audited rather than skipped.',
  },
  '/strategies/puzzles/$mode': {
    path: '/strategies/puzzles/fouc-audit',
    fidelity: 'shell',
    why: 'An unknown mode renders the picker/error branch in app chrome.',
  },
  '/study/$deckId': {
    path: '/study/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a deck page.',
  },
  '/study/$deckId/edit': {
    path: '/study/fouc-audit/edit',
    fidelity: 'shell',
    why: 'Not-found branch of the deck editor (owner-only).',
  },
  '/study/$deckId/practice': {
    path: '/study/fouc-audit/practice',
    fidelity: 'shell',
    why: 'Not-found branch of a practice test.',
  },
  '/tag/$tag': {
    path: '/tag/fouc-audit',
    fidelity: 'content',
    why: 'A tag with no posts still renders the populated tag shell plus its empty state.',
  },
  '/tag/$tag/rss.xml': { path: null, fidelity: 'shell', why: 'RSS feed — not an HTML document.' },
  '/c/$slug/rss.xml': { path: null, fidelity: 'shell', why: 'RSS feed — not an HTML document.' },
  '/builds/$slug/rss.xml': { path: null, fidelity: 'shell', why: 'RSS feed — not an HTML document.' },
  '/games/$gameId/updates/rss.xml': { path: null, fidelity: 'shell', why: 'RSS feed — not an HTML document.' },
  '/news/stories/$slug/rss.xml': { path: null, fidelity: 'shell', why: 'RSS feed — not an HTML document.' },
  '/thread/$rootId': {
    path: '/thread/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a thread permalink.',
  },
  '/controller/$code': {
    path: '/controller/FOUC00',
    fidelity: 'shell',
    why: 'Pad page with no live pairing: renders the not-found state.',
  },
  '/connections/u/$id': {
    path: '/connections/u/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a user-made Connections grid.',
  },
  '/jams/$slug': {
    path: '/jams/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a game jam page.',
  },
  '/tournaments/$id': {
    path: '/tournaments/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a tournament page.',
  },
  '/u/$handle/rss.xml': { path: null, fidelity: 'shell', why: 'RSS feed — not an HTML document.' },
  '/u/$userid/': {
    path: '/u/fouc-audit/',
    fidelity: 'shell',
    why: 'Not-found branch of a user profile.',
  },
  '/u/$userid/post/$postid': {
    path: '/u/fouc-audit/post/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a post permalink.',
  },
  '/user-builds/$slug': {
    path: null,
    fidelity: 'shell',
    why: 'Redirects to /builds/$slug before any paint of its own; that page is audited.',
  },
  '/v/$slug': {
    path: '/v/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a vibe page; pulls `vibe.css`.',
  },
  '/wager/$id': {
    path: '/wager/fouc-audit',
    fidelity: 'shell',
    why: 'Not-found branch of a wager page.',
  },
};

/**
 * Static paths excluded from the audit, each with the reason.
 *
 * The only acceptable reason is "this route does not produce an HTML document a
 * human looks at". Anything that renders through `__root.tsx` is in scope — a
 * legal page, an offline fallback and a 404 all have a first paint to protect.
 */
export const EXCLUDED_STATIC_PATHS = {
  '/ads.txt':
    'Server route (`ads[.]txt.ts`) emitting text/plain — no document, no cascade, nothing to flash.',
  '/blog/rss.xml': 'Server route emitting an RSS feed; a feed reader does not paint it.',
  '/news/rss.xml': 'Server route emitting an RSS feed; a feed reader does not paint it.',
  '/sitemap.xml': 'Server route emitting XML for crawlers, not an HTML document.',
  '/robots.txt': 'Static file served from `public/`, not a React page.',
  '/im/join': 'Answers with a redirect to /join; it never paints.',
  '/im/join/$code': 'Answers with a redirect to /join/$code; it never paints.',
  '/handle': 'Server route that resolves a handle and answers with a redirect; it never paints.',
  '/rmh-internal-affairs':
    'Server route serving a prebuilt static bundle with its own stylesheet, outside the React tree and the `--site-*` contract entirely.',
  '/.well-known/apple-app-site-association': 'Server route emitting JSON for iOS universal links.',
  '/.well-known/assetlinks.json': 'Server route emitting JSON for Android app links.',
  '/api': 'The JSON API tier — no documents are served from it.',
};

/** True for a path that is part of the JSON API rather than a page. */
const isApiPath = (p) => p === '/api' || p.startsWith('/api/');

/**
 * Every `fullPath` the generated route tree declares, with the source file it
 * came from. The file matters: a `.ts` route is a server route (JSON, XML,
 * a redirect) and a `.tsx` route is a React page, and only the second kind can
 * flash.
 */
export function parseRouteTree(treePath = ROUTE_TREE) {
  const src = readFileSync(treePath, 'utf8');

  // `import { Route as FooRouteImport } from './routes/<file>'`
  const importToFile = new Map();
  for (const m of src.matchAll(/import \{ Route as (\w+) \} from '\.\/routes\/([^']+)'/g)) {
    importToFile.set(m[1], m[2]);
  }

  // `const FooRoute: typeof FooRouteImport = FooRouteImport.update({ id: '…', path: '…', … })`. The type is there when
  // scripts/gen-route-tree.ts wrote the file, and not when Vite did.
  const routes = [];
  const blockRe = /const (\w+)(?:: typeof \w+)? =\s+(\w+)\.update\(\{\s*id: '([^']*)',(?:\s*path: '([^']*)',)?/g;
  for (const m of src.matchAll(blockRe)) {
    const [, , importName, id, path] = m;
    routes.push({ importName, id, path: path ?? null, file: importToFile.get(importName) ?? null });
  }

  // The declared, fully-resolved URLs. `FileRoutesByFullPath` is the generated
  // map of every addressable path, which is what we audit against; the blocks
  // above only give per-segment paths.
  const fullPaths = [...new Set([...src.matchAll(/fullPath: '([^']*)'/g)].map((m) => m[1]))];

  return { routes, fullPaths, importToFile };
}

/**
 * The audit's route set.
 *
 * Returns `{ audited, skipped, unaccounted }`. `unaccounted` is the gate's
 * tripwire: a path that is neither audited nor deliberately excluded. It is
 * always empty in a healthy tree, and the moment someone adds a route it is not,
 * until they say what the new page's FOUC posture is.
 */
export function collectRoutes() {
  const { fullPaths } = parseRouteTree();

  const audited = [];
  const skipped = [];
  const unaccounted = [];

  for (const full of fullPaths.sort()) {
    if (isApiPath(full)) continue;

    if (Object.prototype.hasOwnProperty.call(EXCLUDED_STATIC_PATHS, full)) {
      skipped.push({ route: full, why: EXCLUDED_STATIC_PATHS[full], fidelity: 'excluded' });
      continue;
    }

    if (full.includes('$')) {
      const fixture = DYNAMIC_ROUTE_FIXTURES[full];
      if (!fixture) {
        unaccounted.push(full);
        continue;
      }
      if (fixture.path === null) {
        skipped.push({ route: full, why: fixture.why, fidelity: 'excluded' });
      } else {
        audited.push({
          route: full,
          url: fixture.path,
          fidelity: fixture.fidelity,
          why: fixture.why,
        });
      }
      continue;
    }

    // A static path that ends in a file extension is a server route by
    // convention in this tree (`…rss.xml`, `….txt`); anything else is a page.
    if (/\.[a-z0-9]{2,5}$/i.test(full)) {
      unaccounted.push(full);
      continue;
    }

    audited.push({ route: full, url: full, fidelity: 'content', why: 'Static page.' });
  }

  return { audited, skipped, unaccounted };
}
