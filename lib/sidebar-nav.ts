/**
 * Canonical top-level site navigation (client-safe). Single source of truth for
 * both the rendered nav (`components/shell/GlobeNav` and the sidebar) and the reorder editor (`components/site/SidebarEditMode`),
 * so the two never drift. Named "sidebar" for the left rail this predates.
 *
 * Each item has a stable `id`: leaves use their href (`/library`), groups use
 * `group:<name>`. Every destination is a leaf today — Services and Ventures were
 * the last two groups and are now plain links to their own hub pages — but the
 * group shape stays supported, since the rail and the hub both still render it.
 * The user's saved order + hidden set (see `lib/home-widgets.ts` `SidebarPref` /
 * `SIDEBAR_NAV_IDS`) is validated against these ids, so renaming an id is a data
 * migration — keep them stable.
 */
import {
  Home,
  Library,
  Wand2,
  ShieldCheck,
  TrendingUp,
  Inbox,
  ShoppingBag,
  Compass,
  Users,
  Terminal,
  LayoutGrid,
  Rocket,
  Gamepad2,
  Newspaper,
  Wrench,
  type LucideIcon,
} from 'lucide-react';

export type NavBadge = 'inbox' | 'admin-review';

// `id` is the stable customization key; `tKey` is the i18n key (namespace
// "feed"); `label` is the English fallback.
export type NavLeaf = {
  id: string;
  href: string;
  tKey: string;
  label: string;
  icon: LucideIcon;
  requiresAuth?: boolean;
  requiresAdmin?: boolean;
  badge?: NavBadge;
  external?: boolean;
  /**
   * Extra paths that light this pin even though it navigates to `href`.
   *
   * For the pins that stand for a DESTINATION rather than a URL — "Games &
   * Apps" is one pin over two indexable catalogs — the visitor can be on a page
   * the pin represents but does not link to. Without this the rail reads as
   * "you are nowhere" on `/apps`, which is worse than the extra route costing
   * its own pin. Matched exactly like `href` (prefix, `/` segment-aware).
   */
  altHrefs?: string[];
};
export type NavGroup = {
  id: string;
  group: string;
  tKey: string;
  label: string;
  icon: LucideIcon;
  children: NavLeaf[];
};
export type NavItem = NavLeaf | NavGroup;

export const isNavGroup = (item: NavItem): item is NavGroup => 'group' in item;

// Top-level nav — one entry per destination, each its own pin on the hub's globe.
// "Services" (our standalone product verticals) and "RMH Ventures" (the brand
// microsites) are hub PAGES rather than expanding groups, so a family of related
// destinations costs the globe one pin instead of one per member. The order
// below is the default rail order; users can reorder/hide it (§15).
export const SIDEBAR_NAV: NavItem[] = [
  {
    id: '/',
    href: '/',
    tKey: 'nav-home',
    label: 'Home',
    icon: Home,
  },
  // `/explore` is now the only discovery destination — search, tabs and the AI
  // ask live on it, and `/search` redirects in. (They were two "Explore"
  // surfaces: the nav sent people to one, the sitemap listed the other, and
  // each had half the feature.) The `id` stays `/search`: it is the
  // customization key validated against `SIDEBAR_NAV_IDS`
  // (`lib/home-widgets.ts`), so renaming it would silently drop this entry from
  // every user's saved rail order.
  {
    id: '/search',
    href: '/explore',
    tKey: 'nav-explore',
    label: 'Explore',
    icon: Compass,
  },
  {
    id: '/messages',
    href: '/messages',
    tKey: 'nav-inbox',
    label: 'Inbox',
    icon: Inbox,
    requiresAuth: true,
    badge: 'inbox',
  },
  {
    id: '/create',
    href: '/create',
    tKey: 'nav-create',
    label: 'Create',
    icon: Wand2,
  },
  // The player's counterpart to Create. `/games` and `/apps` are two indexable
  // catalogs, but they are one destination — "show me what was made here" — so
  // they cost the globe ONE pin, the same trade Services and Ventures make
  // below. The pin lands on `/games`, and the two catalogs carry a shared
  // link-tab strip (`components/create/CatalogTabs`) that crosses
  // between them, so Apps is one visible tap from the pin rather than a second
  // one. Before this they had no pin at all: `/create` dropped its Apps tab
  // when the catalogs became their own pages, which left `/apps` reachable only
  // from search and the `?tab=apps` redirect.
  // `altHrefs` is what makes the one-pin trade honest: the pin navigates to
  // `/games`, but `/apps` is the same destination, so it lights the same pin
  // instead of leaving the rail with nothing marked.
  {
    id: '/games',
    href: '/games',
    tKey: 'nav-games',
    label: 'Games & Apps',
    icon: Gamepad2,
    altHrefs: ['/apps'],
  },
  // RMH News (owner, 2026-11-23: "add it to the sidebar"): the public-feed headlines at /news, near the top of the
  // places so it stays in the sidebar at small window heights. It was reachable only from the /secret page before.
  {
    id: '/news',
    href: '/news',
    tKey: 'nav-news',
    // The sidebar says "News"; the page's own title stays "RMH News" (owner, 2026-11-24).
    label: 'News',
    icon: Newspaper,
  },
  {
    id: '/library',
    href: '/library',
    tKey: 'nav-library',
    label: 'Library',
    icon: Library,
  },
  {
    id: '/communities',
    href: '/communities',
    tKey: 'nav-communities',
    label: 'Communities',
    icon: Users,
  },
  {
    id: '/store',
    href: '/store',
    tKey: 'nav-store',
    label: 'Store',
    icon: ShoppingBag,
  },
  // Arcade is no longer its own destination: the Arcade Pass (daily challenges + the
  // player leaderboard) is a section of Create's Games tab, under Ranked.
  // `/arcade` stays alive as a redirect there, so old links still land.
  {
    id: '/predictions',
    href: '/predictions',
    tKey: 'nav-predictions',
    label: 'Predictions',
    icon: TrendingUp,
  },
  // RMexcHange is not a place here (owner, 2026-12-15: "remove 'rmhexchange' out of the main sidebar and out of the
  // globe, and keep it in services"). It had a pin next to Predictions from 2026-12-04; it is now a listing on the
  // /services hub (components/hubs/identities.ts SERVICES), and its catalog entry is a `service`, which the library and
  // store leave out (owner, 2026-12-22). A saved Layout that still names /rmexchange drops it when parsed
  // (lib/home-widgets.ts SIDEBAR_NAV_IDS).
  {
    id: '/developer',
    href: '/developer',
    tKey: 'nav-developer',
    label: 'Developer',
    icon: Terminal,
  },
  // §15.7: Services is a plain link to the /services hub page (the former
  // expanding group died per §12.8). Its listings (/homes, /rmhladder,
  // /rideshare, /rmexchange and the rest) live on that page and stay reachable directly.
  {
    id: '/services',
    href: '/services',
    tKey: 'nav-services',
    label: 'Services',
    icon: LayoutGrid,
  },
  // Ventures follows Services: a plain link to its own hub page rather than a
  // group. As a group its four children were flattened into four separate
  // destinations on the hub — four of fourteen spent on one arm of the company,
  // and the two longest names ("Adaptive Intelligence", "RMH Deeplink") crowding
  // the nav with labels nothing had room for. The microsites live as tabs on /ventures and stay reachable directly.
  {
    id: '/ventures',
    href: '/ventures',
    // A short key of its own: the /ventures page title reads `nav-ventures` ("RMH Ventures") and keeps it.
    tKey: 'nav-ventures-short',
    label: 'Ventures',
    icon: Rocket,
  },
  // Admin is never reordered/hidden (its id isn't in SIDEBAR_NAV_IDS), so it
  // stays pinned to the bottom of the rail and only renders for admins.
  {
    id: '/admin',
    href: '/admin',
    tKey: 'nav-admin',
    label: 'Admin',
    icon: ShieldCheck,
    requiresAdmin: true,
    badge: 'admin-review',
  },
];

/**
 * Places a viewer may add to the stem's places but that are not on the globe and are not in the sidebar by default
 * (owner, 2026-12-18: "allow the toolbox to be pinned to the left sidebar"). Each one is shown only while its id is in
 * the viewer's `pinned` list (`SidebarPref`, Settings → Layout, or the pin button on the place's own page), and every
 * id here is in `SIDEBAR_PINNABLE_IDS` (lib/home-widgets.ts), which validates the saved list. Unpinning, not hiding,
 * takes one out again.
 */
export const SIDEBAR_PINNABLE: readonly NavLeaf[] = [
  {
    id: '/tools',
    href: '/tools',
    tKey: 'nav-toolbox',
    label: 'Toolbox',
    icon: Wrench,
  },
];

/** Whether `id` names a place that is in the sidebar only once a viewer pins it ({@link SIDEBAR_PINNABLE}). */
export function isPinnablePlace(id: string): boolean {
  return SIDEBAR_PINNABLE.some((place) => place.id === id);
}

/**
 * Whether `pathname` is "inside" a nav leaf — the one definition of what lights
 * a pin, used by the desktop rail and by the globe's you-are-here orientation.
 *
 * It lived twice, once in the old nav rail and once in the old globe, which is
 * how `/apps` came to be marked in neither: a second copy is a second thing to
 * remember to update. `/` matches only itself (every path starts with it);
 * everything else matches its own path or a `/`-delimited descendant, so
 * `/games` covers `/games/altair` without `/gameshow` covering anything.
 */
export function isNavLeafActive(pathname: string, leaf: Pick<NavLeaf, 'href' | 'altHrefs'>): boolean {
  const matches = (href: string) =>
    href === '/' ? pathname === '/' : pathname === href || pathname.startsWith(`${href}/`);
  return matches(leaf.href) || (leaf.altHrefs?.some(matches) ?? false);
}

/**
 * Apply a user's saved order to a list of nav items. Items whose id is present
 * in `order` come first, in the saved order; any item not in `order` keeps its
 * default relative position afterwards. This is forward-safe: a newly shipped
 * tab (absent from an older saved order) still appears rather than vanishing,
 * and non-orderable items like Admin (never in `order`) fall to the end.
 */
export function orderNavItems<
  T extends {
    id: string;
  },
>(items: T[], order: string[]): T[] {
  if (!order.length) return items.slice();
  const byId = new Map(items.map((it) => [it.id, it]));
  const used = new Set<string>();
  const out: T[] = [];
  for (const id of order) {
    const it = byId.get(id);
    if (it && !used.has(id)) {
      out.push(it);
      used.add(id);
    }
  }
  for (const it of items) if (!used.has(it.id)) out.push(it);
  return out;
}

/**
 * Every nav item the shell names as a section (`components/shell/sections.ts`): Feed, Inbox, Explore, Create, Games.
 * `/sections` lists them first, so its "More places" leaves them out.
 */
export const SECTION_NAV_IDS: ReadonlySet<string> = new Set(['/', '/search', '/messages', '/create', '/games']);

/**
 * The four the desktop sidebar prints as the fixed words at its top (owner, 2026-12-02: Feed, Inbox, Explore, Create).
 * Games is a section too but leads the list of places below them, so the sidebar's places and the Layout editor
 * leave out only these four.
 */
export const SIDEBAR_WORD_NAV_IDS: ReadonlySet<string> = new Set(['/', '/search', '/messages', '/create']);

/**
 * Every place the Layout editor and the sidebar arrange: the nav items that are not section words, with the pinned
 * {@link SIDEBAR_PINNABLE} places after Developer (their default spot, beside the other things the studio builds) and
 * Admin still last.
 */
export function arrangeablePlaces(pinned: readonly string[] = []): NavItem[] {
  const places: NavItem[] = SIDEBAR_NAV.filter((item) => !SIDEBAR_WORD_NAV_IDS.has(item.id));
  const extra = SIDEBAR_PINNABLE.filter((place) => pinned.includes(place.id));
  if (extra.length > 0) places.splice(places.findIndex((item) => item.id === '/developer') + 1, 0, ...extra);
  return places;
}

/**
 * The desktop sidebar's list of places with the viewer's saved arrangement
 * applied (Settings → Layout): every nav item that is not a section word, plus
 * the pinned optional places, in the saved order, minus the hidden ones. The
 * sidebar and the editor both read this, so what the editor shows is what the
 * sidebar draws.
 */
export function sidebarPlaces(
  order: readonly string[],
  hidden: readonly string[],
  pinned: readonly string[] = [],
): NavItem[] {
  const hiddenSet = new Set(hidden);
  const ordered = orderNavItems(arrangeablePlaces(pinned), [...order]);
  // Games leads the places (owner, 2026-12-02). A saved arrangement that predates it would append it at the end, so a
  // viewer who has not placed it themselves still sees it first; once they place it, their order wins.
  const games = ordered.findIndex((item) => item.id === '/games');
  if (games > 0 && !order.includes('/games')) ordered.unshift(...ordered.splice(games, 1));
  return ordered.filter((item) => !hiddenSet.has(item.id));
}

/**
 * The stem's groups of places (Meniscus, 2026-12-08): what you play and read, what you buy and trade, and what the
 * studio builds and runs. The index draws one hairline between groups. A place keeps its own position in the viewer's
 * saved order inside its group; a place in no group (a new one, or Admin) joins the last.
 */
export const NAV_CLUSTERS: readonly (readonly string[])[] = [
  ['/games', '/news', '/library', '/communities'],
  ['/store', '/predictions'],
  ['/developer', '/tools', '/services', '/ventures', '/admin'],
];

/** `leaves` sorted into {@link NAV_CLUSTERS}, each keeping its order; empty groups are dropped. */
export function clusterPlaces<T extends { id: string }>(leaves: readonly T[]): T[][] {
  const groups: T[][] = NAV_CLUSTERS.map(() => []);
  for (const leaf of leaves) {
    const at = NAV_CLUSTERS.findIndex((ids) => ids.includes(leaf.id));
    groups[at < 0 ? groups.length - 1 : at]!.push(leaf);
  }
  return groups.filter((group) => group.length > 0);
}

/** The icon of the nav leaf that `href` lands on (the stem draws the four section words with the globe's own pins). */
export function navIconFor(href: string): LucideIcon | undefined {
  for (const item of SIDEBAR_NAV) {
    if (isNavGroup(item)) continue;
    if (item.href === href) return item.icon;
  }
  return undefined;
}

/** The leaf a nav id names, among the places a viewer may arrange: every nav leaf but Admin, and the pinned optional places. */
export function arrangeableLeaves(pinned: readonly string[]): Map<string, NavLeaf> {
  const leaves = new Map<string, NavLeaf>();
  for (const item of SIDEBAR_NAV) if (!isNavGroup(item) && item.id !== '/admin') leaves.set(item.id, item);
  for (const place of SIDEBAR_PINNABLE) if (pinned.includes(place.id)) leaves.set(place.id, place);
  return leaves;
}

/** The four words in the sidebar's order (components/shell/sections.ts SIDEBAR_SECTIONS): Feed, Inbox, Explore, Create. */
const DEFAULT_WORD_ORDER: readonly string[] = ['/', '/messages', '/search', '/create'];

/** The default groups' ids: the four words first, then {@link NAV_CLUSTERS}. Stable, so a saved group keeps its handle. */
export const DEFAULT_SEGMENT_IDS: readonly string[] = ['sections', 'play', 'trade', 'studio'];

/** A group of the desktop sidebar, resolved to its places. */
export interface ResolvedSegment {
  id: string;
  name: string;
  items: NavLeaf[];
}

/**
 * The desktop sidebar's groups (owner, 2026-12-18: "let the segments or sections be customized fully so the sidebar is
 * entirely customizable"). With no saved groups: the four section words, then the places in {@link NAV_CLUSTERS}, in
 * the viewer's saved `order`. With saved groups: those, in order, each with its places. A place in no group (one
 * shipped after the viewer arranged theirs, or just pinned) joins the last group, so nothing new ever vanishes.
 *
 * `includeHidden` keeps hidden places in their groups (the editor greys them; showing one puts it back where it was).
 * Admin is never arranged: the sidebar adds it after the last group for an admin.
 */
export function sidebarSegments(
  pref: {
    order: readonly string[];
    hidden: readonly string[];
    pinned?: readonly string[];
    segments?: readonly { id: string; name: string; items: readonly string[] }[];
  },
  { includeHidden = false }: { includeHidden?: boolean } = {},
): ResolvedSegment[] {
  const pinned = pref.pinned ?? [];
  const leaves = arrangeableLeaves(pinned);
  const placed = new Set<string>();
  const take = (id: string): NavLeaf[] => {
    const leaf = leaves.get(id);
    if (!leaf || placed.has(id)) return [];
    placed.add(id);
    return [leaf];
  };
  let segments: ResolvedSegment[];
  if (pref.segments && pref.segments.length > 0) {
    segments = pref.segments.map((segment) => ({
      id: segment.id,
      name: segment.name,
      items: segment.items.flatMap(take),
    }));
  } else {
    // The words in their fixed order, then the places in the saved order sorted into their clusters.
    const words = DEFAULT_WORD_ORDER.flatMap(take);
    const places = sidebarPlaces(pref.order, [], pinned).filter(
      (item): item is NavLeaf => !isNavGroup(item) && item.id !== '/admin',
    );
    const clusters: NavLeaf[][] = NAV_CLUSTERS.map(() => []);
    for (const leaf of places) {
      const at = NAV_CLUSTERS.findIndex((ids) => ids.includes(leaf.id));
      clusters[at < 0 ? clusters.length - 1 : at]!.push(...take(leaf.id));
    }
    segments = [words, ...clusters].map((items, i) => ({ id: DEFAULT_SEGMENT_IDS[i] ?? `g${i}`, name: '', items }));
  }
  const rest = [...leaves.keys()].flatMap(take);
  if (rest.length > 0) {
    if (segments.length === 0) segments.push({ id: 'g0', name: '', items: [] });
    segments[segments.length - 1]!.items.push(...rest);
  }
  if (includeHidden) return segments;
  const hidden = new Set(pref.hidden);
  return segments.map((segment) => ({ ...segment, items: segment.items.filter((leaf) => !hidden.has(leaf.id)) }));
}

/** The Admin place: drawn after the last group, for an admin only. */
export const ADMIN_PLACE: NavLeaf = SIDEBAR_NAV.find((item): item is NavLeaf => item.id === '/admin')!;
