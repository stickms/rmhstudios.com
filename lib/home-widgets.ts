/**
 * Home dashboard & sidebar customization (§15) — client-safe catalog and
 * parsing (the sync API's zod schema is `lib/home-widgets-schema.ts`). Shared by the layout store, the settings editor, the home rail
 * render, and the sync API. No server imports so the settings UI + the parse
 * helpers can run anywhere.
 *
 * `parseLayoutPref` is intentionally forgiving: unknown widget kinds and
 * unknown sidebar ids are dropped at read time, so a stored layout survives an
 * app/widget being removed later (forward-safe — an acceptance criterion).
 */

export type { LayoutPrefsInput } from './home-widgets-schema';
// ─── Home widgets ──────────────────────────────────────────────────────────

/** Every home-rail / pre-feed widget the user can order. */
export const WIDGET_KINDS = [
  'arcade', // Today's Arcade
  'streak', // Streak / daily wheel
  'continue', // Continue watching / playing (§5)
  'friends', // Friends online (§9)
  'ladder', // RMHLadder digest
  'livenow', // Live now
  'events', // Community events
  'wallet', // Wallet snapshot
] as const;
export type WidgetKind = (typeof WIDGET_KINDS)[number];

const WIDGET_KIND_SET = new Set<string>(WIDGET_KINDS);

export interface WidgetDef {
  kind: WidgetKind;
  /** English fallback label (i18n key is `widget-<kind>` in c-layout). */
  label: string;
  /** lucide-react icon name, resolved by the render surface. */
  iconName: string;
  /** In the default desktop rail stack. */
  defaultDesktop: boolean;
  /** In the (deliberately short) default mobile stack. */
  defaultMobile: boolean;
}

export const WIDGET_CATALOG: Record<WidgetKind, WidgetDef> = {
  arcade: {
    kind: 'arcade',
    label: "Today's Arcade",
    iconName: 'Gamepad2',
    defaultDesktop: true,
    defaultMobile: true,
  },
  streak: {
    kind: 'streak',
    label: 'Streak & wheel',
    iconName: 'Flame',
    defaultDesktop: true,
    defaultMobile: true,
  },
  continue: {
    kind: 'continue',
    label: 'Continue watching',
    iconName: 'History',
    defaultDesktop: true,
    defaultMobile: true,
  },
  friends: {
    kind: 'friends',
    label: 'Friends',
    iconName: 'Users',
    defaultDesktop: true,
    defaultMobile: false,
  },
  ladder: {
    kind: 'ladder',
    label: 'Ladder digest',
    iconName: 'Briefcase',
    defaultDesktop: true,
    defaultMobile: false,
  },
  livenow: {
    kind: 'livenow',
    label: 'Live now',
    iconName: 'Radio',
    defaultDesktop: true,
    defaultMobile: false,
  },
  events: {
    kind: 'events',
    label: 'Community events',
    iconName: 'CalendarDays',
    defaultDesktop: true,
    defaultMobile: false,
  },
  wallet: {
    kind: 'wallet',
    label: 'Wallet',
    iconName: 'Coins',
    defaultDesktop: false,
    defaultMobile: false,
  },
};

/** One entry in a user's ordered home stack. `collapsed` persists per widget. */
export interface HomeStackItem {
  kind: WidgetKind;
  collapsed?: boolean;
}

/** Default desktop rail order — reproduces today's layout. */
export const DEFAULT_HOME_STACK: HomeStackItem[] = WIDGET_KINDS.filter((k) => WIDGET_CATALOG[k].defaultDesktop).map(
  (kind) => ({
    kind,
  }),
);

/** Default mobile pre-feed stack — short, so the feed stays above the fold. */
export const DEFAULT_MOBILE_STACK: HomeStackItem[] = WIDGET_KINDS.filter((k) => WIDGET_CATALOG[k].defaultMobile).map(
  (kind) => ({
    kind,
  }),
);

export const MAX_STACK = WIDGET_KINDS.length;

/**
 * Normalize a stored home stack: keep only known kinds, dedupe (first wins),
 * bound length. `[]` (empty / unset) yields the default desktop stack so an
 * unset row renders today's layout.
 */
export function parseHomeStack(raw: unknown): HomeStackItem[] {
  if (!Array.isArray(raw) || raw.length === 0) return DEFAULT_HOME_STACK;
  const seen = new Set<string>();
  const out: HomeStackItem[] = [];
  for (const entry of raw) {
    if (out.length >= MAX_STACK) break;
    const kind =
      typeof entry === 'string'
        ? entry
        : (
            entry as {
              kind?: unknown;
            }
          )?.kind;
    if (typeof kind !== 'string' || !WIDGET_KIND_SET.has(kind) || seen.has(kind)) continue;
    seen.add(kind);
    const collapsed =
      typeof entry === 'object' &&
      entry !== null &&
      (
        entry as {
          collapsed?: unknown;
        }
      ).collapsed === true;
    out.push(
      collapsed
        ? {
            kind: kind as WidgetKind,
            collapsed: true,
          }
        : {
            kind: kind as WidgetKind,
          },
    );
  }
  return out.length ? out : DEFAULT_HOME_STACK;
}

// ─── Sidebar pin/hide ──────────────────────────────────────────────────────

/**
 * The reorderable top-level sidebar tabs (ids), mirroring the top-level nav in
 * `lib/sidebar-nav.ts`. Kept here (client-safe, no icon imports) so the editor,
 * the sidebar, and the sync API all validate against one list; ids not in this
 * set are dropped at read time (forward-safe). Leaf ids are hrefs; a group id
 * would be `group:<name>`, though every destination is a leaf today. Admin is
 * intentionally excluded — it's always pinned to the bottom of the rail, never
 * reordered or hidden.
 */
export const SIDEBAR_NAV_IDS = [
  '/',
  '/search',
  '/messages',
  '/create',
  '/games',
  '/news',
  '/library',
  '/communities',
  '/store',
  '/predictions',
  '/developer',
  // Both hubs are plain links now (§15.7) — their ids are hrefs, not `group:`
  // keys. An older saved order still naming the groups simply drops those
  // entries at read time and the tabs keep their default position.
  '/services',
  '/ventures',
] as const;

/**
 * Places that are in the sidebar only once pinned (`SIDEBAR_PINNABLE` in lib/sidebar-nav.ts, owner 2026-12-18). They
 * may be pinned and placed in the order, never hidden: unpinning takes one out.
 */
export const SIDEBAR_PINNABLE_IDS = ['/tools'] as const;

/** Every id a saved `pinned` or `order` may name. */
export const SIDEBAR_ARRANGEABLE_IDS = [...SIDEBAR_NAV_IDS, ...SIDEBAR_PINNABLE_IDS] as const;

const SIDEBAR_ID_SET = new Set<string>(SIDEBAR_ARRANGEABLE_IDS);

/**
 * Which places may be hidden from the desktop sidebar: every arrangeable place (owner, 2026-12-18: "let the segments or
 * sections be customized fully so the sidebar is entirely customizable"). The four words at the top (Feed, Inbox,
 * Explore, Create) and the two hub pages were once fixed; they are places like any other now. Nothing is stranded by
 * hiding it: every place stays on the globe (which the desktop sidebar carries in its bulb), on `/sections`, in search
 * and at its URL (§2.6). Pinnable places are not here: unpinning, not hiding, takes one out. Feed is never hidden: it
 * is always in the sidebar (owner, 2026-12-18), so a stored `/` is dropped here.
 */
export const SIDEBAR_HIDEABLE_IDS = SIDEBAR_NAV_IDS.filter((id) => id !== '/');

const SIDEBAR_HIDEABLE_SET = new Set<string>(SIDEBAR_HIDEABLE_IDS);

/** At most this many groups in a saved sidebar, and this long a group's name. */
export const MAX_SIDEBAR_SEGMENTS = 12;
export const MAX_SIDEBAR_SEGMENT_NAME = 32;
/** A group's id: short, lower-case, URL-safe. Only the editor reads it (a React key and a stable handle). */
const SEGMENT_ID = /^[a-z0-9-]{1,24}$/;

/**
 * One group of places in the desktop sidebar, as the viewer arranged it (Settings → Layout). The sidebar draws a
 * hairline between groups, and a group's name, when it has one, over its first place. A place is in at most one group;
 * a hidden place keeps its spot in its group, so showing it again puts it back where it was.
 */
export interface SidebarSegment {
  id: string;
  /** The viewer's own name for the group, shown over it. Empty: no name, only the hairline. */
  name: string;
  items: string[];
}

export interface SidebarPref {
  /** Optional places (`SIDEBAR_PINNABLE_IDS`) the viewer added to the sidebar's places. */
  pinned: string[];
  /** Tab ids hidden from the rail (still reachable via palette/URL). */
  hidden: string[];
  /** Full top-level tab order; [] = the default order in `SIDEBAR_NAV`. Superseded by `segments` once a viewer groups. */
  order: string[];
  /**
   * The viewer's groups, in order, when they have arranged them; absent for the default groups
   * (`sidebarSegments` in lib/sidebar-nav.ts derives those from `order`).
   */
  segments?: SidebarSegment[];
}

function parseSegments(raw: unknown): SidebarSegment[] | undefined {
  if (!Array.isArray(raw) || raw.length === 0) return undefined;
  const seenItems = new Set<string>();
  const seenIds = new Set<string>();
  const out: SidebarSegment[] = [];
  for (const entry of raw.slice(0, MAX_SIDEBAR_SEGMENTS)) {
    if (!entry || typeof entry !== 'object') continue;
    const { id, name, items } = entry as { id?: unknown; name?: unknown; items?: unknown };
    let key = typeof id === 'string' && SEGMENT_ID.test(id) && !seenIds.has(id) ? id : '';
    for (let n = out.length; !key; n += 1) if (!seenIds.has(`g${n}`)) key = `g${n}`;
    seenIds.add(key);
    const kept: string[] = [];
    if (Array.isArray(items)) {
      for (const item of items) {
        if (typeof item === 'string' && SIDEBAR_ID_SET.has(item) && !seenItems.has(item)) {
          seenItems.add(item);
          kept.push(item);
        }
      }
    }
    out.push({
      id: key,
      name: typeof name === 'string' ? name.replace(/\s+/g, ' ').trim().slice(0, MAX_SIDEBAR_SEGMENT_NAME) : '',
      items: kept,
    });
  }
  return out.length > 0 ? out : undefined;
}

/**
 * Normalize a stored sidebar pref: known ids only, order-preserving dedupe, pin
 * wins over hide. `order` is validated against the full orderable set; `hidden`
 * against the hideable subset only; `segments` keeps at most one group per place.
 */
export function parseSidebarPref(raw: unknown): SidebarPref {
  const obj = (raw && typeof raw === 'object' ? raw : {}) as {
    pinned?: unknown;
    hidden?: unknown;
    order?: unknown;
    segments?: unknown;
  };
  const clean = (v: unknown, allowed: Set<string>): string[] => {
    if (!Array.isArray(v)) return [];
    const seen = new Set<string>();
    const out: string[] = [];
    for (const x of v) {
      if (typeof x === 'string' && allowed.has(x) && !seen.has(x)) {
        seen.add(x);
        out.push(x);
      }
    }
    return out;
  };
  const order = clean(obj.order, SIDEBAR_ID_SET);
  const pinned = clean(obj.pinned, SIDEBAR_ID_SET);
  const pinnedSet = new Set(pinned);
  // A destination can't be both pinned and hidden — pin wins.
  const hidden = clean(obj.hidden, SIDEBAR_HIDEABLE_SET).filter((h) => !pinnedSet.has(h));
  const segments = parseSegments(obj.segments);
  return {
    pinned,
    hidden,
    order,
    ...(segments ? { segments } : {}),
  };
}

/** At most this many tools pinned to the Toolbox hub; the catalog is smaller, so this only bounds a bad payload. */
export const MAX_TOOL_PINS = 64;

/**
 * A stored list of pinned Toolbox tools, by shape only: short slugs, in order, without repeats. Which slugs are real
 * tools is `lib/toolbox/pins.ts parseToolPins`, which needs the tool catalog; this file stays catalog-free because the
 * shell's layout store imports it on every page.
 */
export function parseToolPinIds(raw: unknown): string[] {
  if (!Array.isArray(raw)) return [];
  const out: string[] = [];
  for (const value of raw) {
    if (typeof value === 'string' && /^[a-z0-9-]{1,40}$/.test(value) && !out.includes(value)) out.push(value);
    if (out.length >= MAX_TOOL_PINS) break;
  }
  return out;
}

export interface LayoutPref {
  sidebar: SidebarPref;
  homeStack: HomeStackItem[];
  /** The Toolbox's pinned tools (shape only; see `parseToolPinIds`). */
  toolPins: string[];
}

/** Parse a raw LayoutPreference row (or nothing) into applied, safe values. */
export function parseLayoutPref(
  input:
    | {
        sidebar?: unknown;
        homeStack?: unknown;
        toolPins?: unknown;
      }
    | null
    | undefined,
): LayoutPref {
  return {
    sidebar: parseSidebarPref(input?.sidebar),
    homeStack: parseHomeStack(input?.homeStack),
    toolPins: parseToolPinIds(input?.toolPins),
  };
}

/** localStorage mirror keys (flash-free first paint, appearance pattern). */
export const LAYOUT_SIDEBAR_KEY = 'rmh-layout-sidebar';
export const LAYOUT_HOMESTACK_KEY = 'rmh-layout-homestack';
/** The Toolbox's pins on this device (the key they always had, so pins made before the account sync carry over). */
export const LAYOUT_TOOLPINS_KEY = 'rmh-toolbox-pins';
