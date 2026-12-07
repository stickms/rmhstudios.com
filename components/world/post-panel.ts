/**
 * A post opened over the world (docs/world.md, "Owner amendment, 2026-12-06: posts open over the world"): which post is
 * on show and its entries in the browser's history, without React or the DOM. `WorldOverlay` makes one with the
 * browser's history; a test makes one with fakes.
 *
 * The address is the post's own (`/u/<user>/post/<id>`), so it can be copied and shared, and a reload or a shared link
 * opens the post page. Each post shown is an entry written past the router with the browser's own `pushState`, as
 * Explore's modal writes its entry (components/explore/explore-modal-controller.ts), and the steps across them are
 * claimed before the router hears them (lib/explore-pop-guard.ts): the router never navigates, so the page under the
 * world, and the world with it, never unmounts, reloads or rebuilds while a post is open. A route mask would not do:
 * the router's location would change, the feed's route would match again and the world's host would read a new page.
 *
 * A post opened from inside the panel is pushed over the last, so Back steps back through them, and Back off the first
 * closes the panel. Escape, the close button and a press on the world outside step back off every entry at once
 * (`close`). Forward onto an entry over the page on screen opens its post again.
 *
 * There is no `/p/<id>` route: the panel uses the post's canonical address, `/u/<user>/post/<id>`.
 */

/** Marks an entry this panel wrote, beside the router's keys in `history.state`: its depth and the page under it. */
export const WORLD_POST_KEY = '__rmhWorldPost';

/** How long to wait for the Back that leaves the panel's entries before giving up on it. */
export const BACK_TIMEOUT_MS = 600;

/** How long after a touch or a pen's tap opens a post its trailing `click` is swallowed (`swallowNextClick`). */
export const GHOST_CLICK_MS = 500;

/** A post page's address: `/u/<user>/post/<id>`, with or without a trailing slash, search or hash. */
const POST_PATH = /^\/u\/([^/?#]+)\/post\/([^/?#]+)\/?(?:[?#]|$)/;

/** The post a same-origin address names, or null for any other page. */
export function postOf(href: string): { userid: string; postid: string } | null {
  const m = POST_PATH.exec(href);
  if (!m) return null;
  try {
    return { userid: decodeURIComponent(m[1]!), postid: decodeURIComponent(m[2]!) };
  } catch {
    return null;
  }
}

/**
 * After a tile's tap opened a post: a touch's or a pen's tap is followed by a click the browser makes, which is swallowed
 * (`swallowNextClick`, for `GHOST_CLICK_MS`); a mouse's click is the tap itself. Returns the swallow's cancel, or null.
 */
export function swallowTapClick(pointerType: string, target: EventTarget, setTimer: (fn: () => void, ms: number) => () => void): (() => void) | null {
  return pointerType === 'mouse' ? null : swallowNextClick(target, GHOST_CLICK_MS, setTimer);
}

/**
 * Swallow the next `click` on `target` within `ms` (the window, in the capture phase): the click a browser sends after a
 * touch or a pen's tap, which would otherwise land on whatever now sits under the finger (the panel the tap opened).
 * Returns its cancel.
 */
export function swallowNextClick(target: EventTarget, ms: number, setTimer: (fn: () => void, ms: number) => () => void): () => void {
  let cancelTimer: (() => void) | null = null;
  const off = () => {
    target.removeEventListener('click', eat, { capture: true });
    cancelTimer?.();
    cancelTimer = null;
  };
  function eat(event: Event) {
    event.preventDefault();
    event.stopImmediatePropagation();
    off();
  }
  target.addEventListener('click', eat, { capture: true });
  cancelTimer = setTimer(off, ms);
  return off;
}

/** Two addresses on `origin` are the same page, however each spells its escapes. */
export function sameAddress(a: string, b: string, origin: string): boolean {
  try {
    const x = new URL(a, origin);
    const y = new URL(b, origin);
    return x.pathname === y.pathname && x.search === y.search && x.hash === y.hash;
  } catch {
    return a === b;
  }
}

interface Mark {
  depth: number;
  base: string;
}

/** The router's index of an entry (TanStack's `__TSR_index`), or 0. */
const indexOf = (state: unknown): number => {
  const at = typeof state === 'object' && state !== null ? (state as Record<string, unknown>).__TSR_index : undefined;
  return typeof at === 'number' ? at : 0;
};

/** The panel's mark on an entry, or null for any other entry. */
export function postEntry(state: unknown): Mark | null {
  if (typeof state !== 'object' || state === null) return null;
  const mark = (state as Record<string, unknown>)[WORLD_POST_KEY] as Partial<Mark> | undefined;
  return mark && typeof mark.depth === 'number' && mark.depth > 0 && typeof mark.base === 'string'
    ? { depth: mark.depth, base: mark.base }
    : null;
}

/**
 * The address a plain click on a link inside the panel goes to, or null to leave it to the browser: a modified or
 * non-primary click, a link that opens elsewhere or downloads, an address on another origin.
 */
export function panelHref(
  anchor: { href: string; target?: string; hasAttribute?: (name: string) => boolean } | null,
  click: { button: number; metaKey: boolean; ctrlKey: boolean; shiftKey: boolean; altKey: boolean },
  origin: string,
): string | null {
  if (!anchor || click.button !== 0 || click.metaKey || click.ctrlKey || click.shiftKey || click.altKey) return null;
  if ((anchor.target && anchor.target !== '_self') || anchor.hasAttribute?.('download')) return null;
  let url: URL;
  try {
    url = new URL(anchor.href, origin);
  } catch {
    return null;
  }
  if (url.origin !== origin) return null;
  return `${url.pathname}${url.search}${url.hash}`;
}

export interface PostPanelDeps {
  history: {
    state: () => unknown;
    /** The address in the bar: path, search and hash. */
    href: () => string;
    /** The browser's own `pushState`, past the router. */
    push: (state: unknown, href: string) => void;
    go: (delta: number) => void;
  };
  /** The address of the page the router is showing (under the world). */
  showing: () => string;
  /** Whether a post may open over the world now: the world is shown, and not closing or following a link. */
  available: () => boolean;
  /** Two addresses on this origin are the same page, however each spells its escapes. */
  sameAddress: (a: string, b: string) => boolean;
  /** Told of each post shown (its address), and of the panel closing (null). */
  onChange: (href: string | null) => void;
  /** Runs `fn` after `ms`; returns its cancel. */
  setTimer: (fn: () => void, ms: number) => () => void;
  /** A fresh key for each entry, so the router never takes one for the page under it (its scroll, its match). */
  key?: () => string;
}

export interface PostPanel {
  /** The post on show, or null. */
  current: () => string | null;
  /** Open `href` over the world, or show it in place of the post on show, on an entry of its own. */
  show: (href: string) => void;
  /**
   * Close: step back off every entry, then run `then`. When the Back never lands (`BACK_TIMEOUT_MS`) it runs all the
   * same, told the browser is still on one of the panel's entries (`stillOnEntry`), so a link followed then replaces
   * that entry rather than stacking on it, as Explore's modal does (explore-modal-controller.ts).
   */
  close: (then?: (stillOnEntry: boolean) => void) => void;
  /** A Back or Forward, before the router hears it: true when it was the panel's to answer. */
  onPop: () => boolean;
  /**
   * The router moved while a post was open, by a way other than the panel's (a toast's link): the panel lets go of its
   * entries where they are, with no Back, and closes.
   */
  reset: () => void;
}

const randomKey = () => Math.random().toString(36).slice(2, 10);

export function createPostPanel(deps: PostPanelDeps): PostPanel {
  const { history } = deps;
  const key = deps.key ?? randomKey;
  /** The post on show. */
  let shown: string | null = null;
  /** How many of the panel's entries stand over the page now; the current entry is the top one. */
  let depth = 0;
  /** The page under them. */
  let base = '';
  /** A Back off the entries is on its way, and what runs once it lands. */
  let backing = false;
  let after: ((stillOnEntry: boolean) => void) | null = null;
  let cancelTimer: (() => void) | null = null;

  const set = (next: string | null) => {
    if (shown === next) return;
    shown = next;
    deps.onChange(next);
  };

  const landed = (timedOut = false) => {
    cancelTimer?.();
    cancelTimer = null;
    backing = false;
    // A Back that never landed leaves one of the panel's entries current: the next close steps back off it again.
    const mark = timedOut ? postEntry(history.state()) : null;
    depth = mark ? mark.depth : 0;
    const next = after;
    after = null;
    if (next) {
      depth = 0;
      next(mark !== null);
    }
  };

  return {
    current: () => shown,
    show(href) {
      if (backing || !deps.available()) return;
      if (depth === 0) base = deps.showing();
      const k = key();
      // Only what the entry needs: a fresh key of its own, the router's index one past the entry under it (so a step
      // between them is a Back or a Forward to the router after a reload), and the panel's mark. Nothing else of the
      // page's state (another surface's mark) is carried onto it.
      const index = indexOf(history.state()) + 1;
      depth += 1;
      history.push({ key: k, __TSR_key: k, __TSR_index: index, [WORLD_POST_KEY]: { depth, base } satisfies Mark }, href);
      set(href);
    },
    close(then) {
      if (then) after = then;
      set(null);
      if (backing) return;
      if (depth === 0) return landed();
      backing = true;
      history.go(-depth);
      cancelTimer = deps.setTimer(() => landed(true), BACK_TIMEOUT_MS);
    },
    reset() {
      cancelTimer?.();
      cancelTimer = null;
      backing = false;
      after = null;
      depth = 0;
      set(null);
    },
    onPop() {
      const mark = postEntry(history.state());
      const here = history.href();
      if (backing) {
        // The Back off the entries landed on the page under them: claimed, so the router never hears it. Anywhere else
        // (a jump of more steps) is the router's.
        const ours = !mark && deps.sameAddress(here, base);
        landed();
        return ours;
      }
      if (mark) {
        // A step between the panel's entries (Back to the post before, Forward to the next), or Forward onto one from
        // the page under it: only over the page the router is showing, and only while the world can take a post.
        if (!deps.sameAddress(mark.base, deps.showing()) || (depth === 0 && !deps.available())) {
          depth = 0;
          set(null);
          return false;
        }
        base = mark.base;
        depth = mark.depth;
        set(here);
        return true;
      }
      if (depth === 0) return false;
      // Back off the first entry onto the page under it: the panel closes. A jump to another page is the router's.
      depth = 0;
      set(null);
      return deps.sameAddress(here, base);
    },
  };
}

/** Why a post left the reader's view from its menu (RMHarkOverflowMenu's `PostRemoval`). */
type Removal = 'delete' | 'block' | 'mute';

/**
 * What leaves with a post removed from the panel: the feed's items and the world's tiles. A deleted post takes its own
 * items (a repost of it too) and its tile; a blocked or muted author takes every item and tile of theirs.
 */
export function removedBy(
  why: Removal,
  post: { id: string; actualId?: string | null; user?: { id: string; handle?: string | null } | null },
): { item: (item: { id: string; actualId?: string | null; user?: { id: string } | null }) => boolean; tile: (b: { href?: string }) => boolean } {
  const postId = post.actualId ?? post.id;
  const author = post.user ?? null;
  return {
    item: (item) =>
      why === 'delete' ? item.id === postId || item.actualId === postId : !!author && item.user?.id === author.id,
    tile: (b) => {
      const at = b.href ? postOf(b.href) : null;
      if (!at) return false;
      return why === 'delete' ? at.postid === postId : !!author && (at.userid === author.handle || at.userid === author.id);
    },
  };
}
