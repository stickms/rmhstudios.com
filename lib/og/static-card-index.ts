/**
 * Which section card a path shares, as path → card file and nothing else.
 *
 * `buildMeta` (lib/seo) resolves a route's og:image from this on every page, and
 * route `head()`s run in the browser too: at hydration and on every client
 * navigation. It used to read `STATIC_CARDS` (./static-cards), whose eyebrow,
 * title, subtitle and stats exist only for the card renderer, so 13 KB of card
 * copy shipped in the client entry of every page to answer "which file?"
 * (low-bandwidth audit, 2026-11-18). The browser cannot simply skip the lookup:
 * the hydrated `<meta>` tags must match the server's, or React re-renders the
 * whole document.
 *
 * `STATIC_CARDS` stays the source of truth. `lib/__tests__/og-cards.test.ts`
 * fails when this list and it disagree, and names the row to fix.
 */

/**
 * The card design's version, carried on every card URL (`?v=`) here and by
 * `ogCardPath` in lib/seo.
 *
 * Link-preview services (Discord, X, Slack, iMessage) cache an image by its
 * URL, often for weeks, so a card redrawn under the same URL keeps unfurling
 * in the old design. Bump this when the look of the cards changes (not when
 * one card's content does: the renderers key that themselves) and every page's
 * og:image becomes a new URL. `steel` is the Steel redesign of 2026-11-15; `steel-2` (2026-11-23) draws the mark
 * larger and as a vector, and sets every footer at the post card's size.
 */
export const OG_CARD_VERSION = 'steel-2';

/**
 * A card family drawn in an app's own design (L8) carries its own version, so redrawing it moves only its URLs and
 * leaves every other card's preview cache alone. `med-1` (2026-11-25): the RMH Med Schools cards in the app's look
 * (`lib/og/med-card.server.tsx`).
 */
export const MED_CARD_VERSION = 'med-1';

/**
 * The RMH Research cards (paper, researcher, field), drawn as the head of the paper: Literata, the kind word over a
 * rule, the title and one figure (`lib/og/research-card.server.tsx`). `rr-2` (2026-12-18) redraws the `rr-1` card
 * (2026-12-14) on the paper.
 */
export const RESEARCH_CARD_VERSION = 'rr-2';

/**
 * The post card's own version, so a change to how a post is drawn moves only post URLs. `post-1` (2026-12-04): a
 * post that is only a picture or a GIF gives it the larger column instead of a "view this post" placeholder, and a
 * quote-repost keeps its quote beside the picture (`lib/og/post-image.server.tsx`).
 */
export const POST_CARD_VERSION = 'post-1';

/**
 * The RMH Deeplink card in the lapis look (`lib/og/deeplink-card.server.tsx`), 2026-12-07: hatched lapis, gilt frame,
 * IM Fell title and the Zaman astrolabe.
 */
export const DEEPLINK_CARD_VERSION = 'dl-1';

/**
 * The RMH Calculator card, 2026-12-09 (docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md section 8): the
 * catalog art and the new line, "Answers with the working shown.", in the shared frame.
 */
export const CALC_CARD_VERSION = 'calc-1';

/**
 * The Adaptive Intelligence cards in the microsite's own keynote look (`lib/og/ai-card.server.tsx`), 2026-12-13: each
 * page on its own ground (light grey or black), the swirl mark, Inter tracked tight and the page's photograph or plate.
 */
export const AI_CARD_VERSION = 'ai-1';

/**
 * The RMH Deadlock cards in the tracker's own look (`lib/og/deadlock-card.server.tsx`), 2026-12-15: the patina night,
 * the RMHLOCK wordmark in Cinzel, figures in Sofia Sans Extra Condensed, a hero's collage and framed card. `dlk-1`
 * replaces the generic section card on `/deadlock` and adds the player and match cards.
 */
export const DEADLOCK_CARD_VERSION = 'dlk-1';

/** The microsite every Adaptive Intelligence card answers for. */
export const AI_CARD_BASE = '/adaptive-intelligence';

/** Whether a card's path is a page of the Adaptive Intelligence microsite (drawn by `lib/og/ai-card.server.tsx`). */
export function isAiCardPath(path: string): boolean {
  return path === AI_CARD_BASE || path.startsWith(`${AI_CARD_BASE}/`);
}

/** `[path prefix, card file]`, in `STATIC_CARDS` order. */
export const STATIC_CARD_INDEX: readonly (readonly [string, string])[] = [
  ['/', 'default'],
  ['/games', 'games'],
  ['/apps', 'apps'],
  ['/blog', 'blog'],
  ['/elections', 'elections'],
  ['/news', 'news'],
  ['/news/stories', 'news-stories'],
  ['/rmhladder', 'rmhladder'],
  ['/library', 'library'],
  ['/daily', 'daily'],
  ['/market', 'market'],
  ['/store', 'pricing'],
  ['/leaderboard', 'leaderboard'],
  ['/rmh-capital', 'rmh-capital'],
  ['/rmh-datacenter', 'rmh-datacenter'],
  ['/rmh-research', 'rmh-research'],
  ['/rmh-pmc', 'rmh-pmc'],
  ['/deeplink', 'deeplink'],
  ['/ventures', 'ventures'],
  ['/med', 'med'],
  ['/med/live', 'med-live'],
  ['/deadlock', 'deadlock'],
  ['/communities', 'communities'],
  ['/groups', 'groups'],
  ['/create/builds', 'user-builds'],
  ['/create/personas', 'personas'],
  ['/create', 'create'],
  ['/create/builds', 'user-builds'],
  ['/builds', 'user-builds'],
  ['/developer', 'developer'],
  ['/rmh-research/psychology', 'psychology'],
  ['/site-history', 'site-history'],
  ['/progress', 'progress'],
  ['/arcade', 'arcade'],
  ['/compete', 'compete'],
  ['/connections', 'connections'],
  ['/lights-out/boards', 'lights-out-boards'],
  ['/quotes', 'quotes'],
  ['/rmhbox-packs', 'rmhbox-packs'],
  ['/kaikaidebtcounter', 'kaikaidebtcounter'],
  ['/explore', 'explore'],
  ['/sections', 'sections'],
  ['/strategies', 'strategies'],
  ['/controller', 'controller'],
  ['/help', 'help'],
  ['/roadmap', 'roadmap'],
  ['/jams', 'jams'],
  ['/rings', 'rings'],
  ['/rmh-cars', 'cars'],
  ['/rmh-fashion', 'fashion'],
  ['/rebar-rutabaga', 'rebar-rutabaga'],
  ['/services', 'services'],
  ['/homes/rent-split', 'rent-split'],
  ['/homes', 'homes'],
  ['/rmh-cars/rideshare', 'rideshare'],
  ['/tf2/play', 'tf2-play'],
  ['/tf2/workshop', 'tf2-workshop'],
  ['/tf2/loadout', 'tf2-loadout'],
  ['/tf2/hud-editor', 'tf2-hud-editor'],
  ['/tf2', 'tf2'],
  ['/predictions', 'predictions'],
  ['/qotd', 'qotd'],
  ['/tools', 'tools'],
  ['/photo-of-the-day', 'photo-of-the-day'],
  ['/calendar', 'calendar'],
  ['/when', 'when'],
  ['/canvas', 'canvas'],
  ['/museum', 'museum'],
  ['/emoji-packs', 'emoji-packs'],
  ['/study', 'study'],
  ['/slice-it', 'slice-it'],
  ['/rmhbox', 'rmhbox'],
  ['/rmhcalculator', 'rmhcalculator'],
  ['/dunesday', 'dunesday'],
  ['/design', 'design'],
  ['/adaptive-intelligence', 'adaptive-intelligence'],
  ['/adaptive-intelligence/fly', 'ai-fly'],
  ['/adaptive-intelligence/lab', 'ai-lab'],
  ['/adaptive-intelligence/models', 'ai-models'],
  ['/adaptive-intelligence/models/lif', 'ai-model-lif'],
  ['/adaptive-intelligence/models/izhikevich', 'ai-model-izhikevich'],
  ['/adaptive-intelligence/models/hodgkin-huxley', 'ai-model-hodgkin-huxley'],
  ['/adaptive-intelligence/models/multicompartment', 'ai-model-multicompartment'],
  ['/adaptive-intelligence/models/rate', 'ai-model-rate'],
  ['/adaptive-intelligence/simulations', 'ai-simulations'],
  ['/adaptive-intelligence/simulations/brunel-2000', 'ai-sim-brunel-2000'],
  ['/adaptive-intelligence/simulations/potjans-diesmann', 'ai-sim-potjans-diesmann'],
  ['/adaptive-intelligence/simulations/c-elegans', 'ai-sim-c-elegans'],
  ['/adaptive-intelligence/simulations/hh-dt-study', 'ai-sim-hh-dt-study'],
  ['/adaptive-intelligence/simulations/neuromorphic-port', 'ai-sim-neuromorphic-port'],
  ['/adaptive-intelligence/emulator', 'ai-emulator'],
  ['/adaptive-intelligence/method', 'ai-method'],
  ['/adaptive-intelligence/ledger', 'ai-ledger'],
  ['/adaptive-intelligence/compute', 'ai-compute'],
  ['/adaptive-intelligence/neuromorphic', 'ai-neuromorphic'],
  ['/adaptive-intelligence/ethics', 'ai-ethics'],
  ['/adaptive-intelligence/open-problems', 'ai-open-problems'],
  ['/adaptive-intelligence/careers', 'ai-careers'],
  ['/adaptive-intelligence/contact', 'ai-contact'],
  ['/adaptive-intelligence/credits', 'ai-credits'],
  ['/credits', 'credits'],
];

/** By section card file or dynamic card kind; everything else is `OG_CARD_VERSION`. */
const CARD_VERSIONS: Readonly<Record<string, string>> = {
  post: POST_CARD_VERSION,
  rmhcalculator: CALC_CARD_VERSION,
  deeplink: DEEPLINK_CARD_VERSION,
  med: MED_CARD_VERSION,
  'med-live': MED_CARD_VERSION,
  'med-school': MED_CARD_VERSION,
  deadlock: DEADLOCK_CARD_VERSION,
  'deadlock-player': DEADLOCK_CARD_VERSION,
  'deadlock-match': DEADLOCK_CARD_VERSION,
  // Every card that answers for an Adaptive Intelligence page, read off the index so a new page's card is covered.
  ...Object.fromEntries(STATIC_CARD_INDEX.filter(([p]) => isAiCardPath(p)).map(([, f]) => [f, AI_CARD_VERSION])),
};

/** The `?v=` a card URL carries: its family's own version, or the site's. */
export function cardVersionFor(fileOrKind: string): string {
  return CARD_VERSIONS[fileOrKind] ?? OG_CARD_VERSION;
}

/** Longest path first, so the most specific match wins. */
const BY_LENGTH = [...STATIC_CARD_INDEX].sort((a, b) => b[0].length - a[0].length);

const cleanPath = (path: string) => path.split(/[?#]/)[0].replace(/\/+$/, '') || '/';

/**
 * The card of the section a path is in, or null when nothing matches. A page only uses it as its own when it is that
 * section's front page (`cardImageForPath`); the rest is what a page's card falls back to. `/` is exact-matched:
 * without that, every path would "match" the home card by prefix.
 */
export function staticCardFileFor(path: string): string | null {
  const clean = cleanPath(path);
  if (clean === '/') return BY_LENGTH.find(([p]) => p === '/')?.[1] ?? null;
  return BY_LENGTH.find(([p]) => p !== '/' && (clean === p || clean.startsWith(`${p}/`)))?.[1] ?? null;
}

/**
 * Where a card file's image lives. Only `default` is a committed PNG; every other
 * section card is rendered on request by `/api/og/section/$file`.
 */
export function staticCardImageFor(file: string): string {
  return file === 'default'
    ? `/images/og/default.png?v=${OG_CARD_VERSION}`
    : `/api/og/section/${file}?v=${cardVersionFor(file)}`;
}

/** `/games/store/altair` as one segment of a URL. `~` is in no page path and needs no escaping. */
const PATH_JOIN = '~';

/** The card drawn from a page's own title, description and picture (`/api/og/page/$path`). */
function pageCardPath(path: string): string {
  return `/api/og/page/${encodeURIComponent(path.slice(1).replaceAll('/', PATH_JOIN))}?v=${cardVersionFor(staticCardFileFor(path) ?? '')}`;
}

const isPagePath = (path: string) =>
  /^\/[\w@][\w./@-]*$/.test(path) && !path.includes('..') && !/^\/(?:api|_)/.test(path) && path.length <= 300;

/** The page a card URL is about, or null when it is not a page's path. The inverse of `pageCardPath`. */
export function pagePathOf(segment: string): string | null {
  const path = `/${segment.replaceAll(PATH_JOIN, '/')}`;
  return isPagePath(path) ? path : null;
}

/**
 * The card a page unfurls with when it names none: the home page's file, a section's own card on its front page, and on
 * every other page the card drawn from that page. No two pages share one.
 */
export function cardImageForPath(path: string): string {
  const clean = cleanPath(path);
  const section = STATIC_CARD_INDEX.find(([p]) => p === clean)?.[1];
  if (section) return staticCardImageFor(section);
  // A path the card route would refuse (an identifier with escapes in it) keeps its section's card.
  if (!isPagePath(clean)) return staticCardImageFor(staticCardFileFor(clean) ?? 'default');
  return pageCardPath(clean);
}
