import { readJson, writeJson } from '@/lib/core/persist';
import { create } from 'zustand';
import {
  parseLayoutPref,
  parseToolPinIds,
  type HomeStackItem,
  type SidebarPref,
  type SidebarSegment,
  type WidgetKind,
  LAYOUT_SIDEBAR_KEY,
  LAYOUT_HOMESTACK_KEY,
  LAYOUT_TOOLPINS_KEY,
} from '@/lib/home-widgets';
import type { LayoutPrefsInput } from '@/lib/home-widgets-schema';
import { getLayoutPrefsApi, setLayoutPrefsApi } from '@/lib/preferences/preferences.contract';
import { api } from '@/lib/contract/client';

/**
 * Layout customization store (§15) — the applied sidebar arrangement, home widget
 * stack and the Toolbox's pinned tools. Same lifecycle as the theme/nav stores: a
 * localStorage mirror is read synchronously on `hydrate()` and the account row is
 * fetched right after (cross-device source of truth). For a member the root loader
 * also sends the account's sidebar and pins with the page (`seed`), which the shell
 * draws before this store hydrates, so a reload never moves the sidebar. Mutations
 * persist to both the mirror and `/api/preferences/layout`. Signed-out visitors keep
 * the mirror only; it syncs up on their next save while signed in.
 */

/** Whether saves go to the account: false once `hydrate` learned the viewer is signed out. */
let remoteSync = true;

async function persist(body: { sidebar?: SidebarPref; homeStack?: HomeStackItem[]; toolPins?: string[] }) {
  if (!remoteSync) return;
  try {
    // The store holds plain string ids; the server validates them against the known set.
    await api(setLayoutPrefsApi, {
      body: body as LayoutPrefsInput,
    });
  } catch {
    /* best-effort — the mirror already reflects the change locally */
  }
}

interface LayoutStore {
  sidebar: SidebarPref;
  homeStack: HomeStackItem[];
  /** The Toolbox's pinned tools by slug, shape-checked only (`lib/toolbox/pins.ts` drops unknown tools). */
  toolPins: string[];
  hydrated: boolean;
  /**
   * Read the mirror synchronously, then reconcile with the account row. Pass
   * `remote: false` for a signed-out viewer, who has no account row to fetch, and
   * the root loader's `seed` for a member, which wins over this device's mirror.
   */
  hydrate: (opts?: { remote?: boolean; seed?: { sidebar: SidebarPref; toolPins: string[] } | null }) => void;
  /** Persist the Toolbox's pinned tools, in order. */
  setToolPins: (pins: string[]) => void;
  togglePin: (id: string) => void;
  toggleHidden: (id: string) => void;
  /** Persist a new full top-level sidebar tab order. */
  setSidebarOrder: (order: string[]) => void;
  /** Persist the viewer's own groups of places (Settings → Layout). */
  setSidebarSegments: (segments: SidebarSegment[]) => void;
  /** Persist a whole new arrangement at once: groups, and which places are pinned (lib/sidebar-arrange.ts). */
  setSidebar: (sidebar: SidebarPref) => void;
  /** Clear sidebar order, groups and hidden back to the default rail. */
  resetSidebar: () => void;
  setHomeStack: (stack: HomeStackItem[]) => void;
  addWidget: (kind: WidgetKind) => void;
  removeWidget: (kind: WidgetKind) => void;
  toggleCollapsed: (kind: WidgetKind) => void;
}

const DEFAULT_SIDEBAR: SidebarPref = {
  pinned: [],
  hidden: [],
  order: [],
};

/**
 * Edited since `hydrate()` started. The account fetch resolves after first
 * paint; an edit made before it lands (and already PUT to the account) must
 * not be overwritten by the older row it returns. Per field, because each
 * mutation persists only its own field.
 */
const editedSinceHydrate = {
  sidebar: false,
  homeStack: false,
  toolPins: false,
};

export const useLayoutStore = create<LayoutStore>((set, get) => ({
  sidebar: DEFAULT_SIDEBAR,
  homeStack: [],
  toolPins: [],
  hydrated: false,

  hydrate: (opts) => {
    const remote = opts?.remote !== false;
    // Once per page, unless the viewer signed in or out since: then the account (or this device) is the source now.
    if (get().hydrated && remote === remoteSync) return;
    remoteSync = remote;
    editedSinceHydrate.sidebar = false;
    editedSinceHydrate.homeStack = false;
    editedSinceHydrate.toolPins = false;
    // Synchronous mirror read first (no flash), normalized through the parser.
    const applied = parseLayoutPref({
      sidebar: readJson<unknown>(LAYOUT_SIDEBAR_KEY, {}),
      homeStack: readJson<unknown>(LAYOUT_HOMESTACK_KEY, []),
      toolPins: readJson<unknown>(LAYOUT_TOOLPINS_KEY, []),
    });
    // The account's copy, sent with the page, is newer than this device's mirror: the page was drawn from it.
    const seed = remoteSync ? opts?.seed : null;
    if (seed) {
      writeJson(LAYOUT_SIDEBAR_KEY, seed.sidebar);
      writeJson(LAYOUT_TOOLPINS_KEY, seed.toolPins);
    }
    set({
      sidebar: seed?.sidebar ?? applied.sidebar,
      homeStack: applied.homeStack,
      toolPins: seed?.toolPins ?? applied.toolPins,
      hydrated: true,
    });
    // Then reconcile with the account (cross-device). 401 for signed-out is fine.
    if (!remoteSync) return;
    api(getLayoutPrefsApi)
      .then((d) => {
        const server = parseLayoutPref(d);
        const patch: Partial<Pick<LayoutStore, 'sidebar' | 'homeStack' | 'toolPins'>> = {};
        if (!editedSinceHydrate.sidebar) {
          writeJson(LAYOUT_SIDEBAR_KEY, server.sidebar);
          patch.sidebar = server.sidebar;
        }
        if (!editedSinceHydrate.homeStack) {
          writeJson(LAYOUT_HOMESTACK_KEY, server.homeStack);
          patch.homeStack = server.homeStack;
        }
        if (!editedSinceHydrate.toolPins) {
          writeJson(LAYOUT_TOOLPINS_KEY, server.toolPins);
          patch.toolPins = server.toolPins;
        }
        set(patch);
      })
      .catch(() => {});
  },

  togglePin: (id) => {
    const current = get().sidebar;
    const { pinned, hidden } = current;
    const next: SidebarPref = pinned.includes(id)
      ? {
          ...current,
          pinned: pinned.filter((p) => p !== id),
        }
      : // Pinning implies un-hiding (can't be both).
        {
          ...current,
          pinned: [...pinned, id],
          hidden: hidden.filter((h) => h !== id),
        };
    editedSinceHydrate.sidebar = true;
    writeJson(LAYOUT_SIDEBAR_KEY, next);
    set({
      sidebar: next,
    });
    void persist({
      sidebar: next,
    });
  },

  toggleHidden: (id) => {
    const current = get().sidebar;
    const { pinned, hidden } = current;
    const next: SidebarPref = hidden.includes(id)
      ? {
          ...current,
          hidden: hidden.filter((h) => h !== id),
        }
      : {
          ...current,
          pinned: pinned.filter((p) => p !== id),
          hidden: [...hidden, id],
        };
    editedSinceHydrate.sidebar = true;
    writeJson(LAYOUT_SIDEBAR_KEY, next);
    set({
      sidebar: next,
    });
    void persist({
      sidebar: next,
    });
  },

  setSidebarOrder: (order) => {
    const next: SidebarPref = {
      ...get().sidebar,
      order,
    };
    editedSinceHydrate.sidebar = true;
    writeJson(LAYOUT_SIDEBAR_KEY, next);
    set({
      sidebar: next,
    });
    void persist({
      sidebar: next,
    });
  },

  setSidebarSegments: (segments) => {
    const next: SidebarPref = {
      ...get().sidebar,
      segments,
    };
    editedSinceHydrate.sidebar = true;
    writeJson(LAYOUT_SIDEBAR_KEY, next);
    set({
      sidebar: next,
    });
    void persist({
      sidebar: next,
    });
  },

  setSidebar: (next) => {
    editedSinceHydrate.sidebar = true;
    writeJson(LAYOUT_SIDEBAR_KEY, next);
    set({
      sidebar: next,
    });
    void persist({
      sidebar: next,
    });
  },

  resetSidebar: () => {
    const next: SidebarPref = {
      pinned: [],
      hidden: [],
      order: [],
    };
    editedSinceHydrate.sidebar = true;
    writeJson(LAYOUT_SIDEBAR_KEY, next);
    set({
      sidebar: next,
    });
    void persist({
      sidebar: next,
    });
  },

  setToolPins: (pins) => {
    const next = parseToolPinIds(pins);
    editedSinceHydrate.toolPins = true;
    writeJson(LAYOUT_TOOLPINS_KEY, next);
    set({
      toolPins: next,
    });
    void persist({
      toolPins: next,
    });
  },

  setHomeStack: (stack) => {
    editedSinceHydrate.homeStack = true;
    writeJson(LAYOUT_HOMESTACK_KEY, stack);
    set({
      homeStack: stack,
    });
    void persist({
      homeStack: stack,
    });
  },

  addWidget: (kind) => {
    const stack = get().homeStack;
    if (stack.some((w) => w.kind === kind)) return;
    get().setHomeStack([
      ...stack,
      {
        kind,
      },
    ]);
  },

  removeWidget: (kind) => {
    get().setHomeStack(get().homeStack.filter((w) => w.kind !== kind));
  },

  toggleCollapsed: (kind) => {
    get().setHomeStack(
      get().homeStack.map((w) =>
        w.kind === kind
          ? {
              ...w,
              collapsed: !w.collapsed,
            }
          : w,
      ),
    );
  },
}));
