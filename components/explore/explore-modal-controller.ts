/**
 * The `~` modal's state and its history entry, without React or the DOM (docs/flyover.md, "Explore over any page"):
 * `./ExploreModalHost` makes one with the browser's history and the router, and a test makes one with fakes.
 *
 * Opening writes a history entry for the same page with `?explore` on its address, through the browser's own
 * `pushState`, so the router never hears of it. Closing steps back off that entry, and the host claims that step
 * before the router's listener can hear it (`lib/explore-pop-guard.ts`), so the page underneath is never navigated,
 * re-rendered or loaded again. Forward onto the entry opens the modal again. Following a link from the modal steps back
 * first and then navigates, so the history holds the page, then the link, as if the modal had never been there. An
 * address that came with `?explore` has already lost it to the guard, before the router read it; once the page is on
 * screen the controller opens the modal on top, as `~` does (`routeSettled`).
 */
import {
  isExploreEntry,
  markExploreEntry,
  unmarkExploreEntry,
  withExploreParam,
  withoutExploreParam,
  type ExploreModalRequest,
} from '@/lib/explore-modal';
import { takePendingExploreOpen } from '@/lib/explore-pop-guard';

/** How long to wait for the Back that leaves the modal's entry before giving up on it. */
export const BACK_TIMEOUT_MS = 600;

export interface ExploreModalControllerDeps {
  history: {
    state: () => unknown;
    /** The address in the bar: path, search and hash. */
    href: () => string;
    /** The browser's own `pushState` and `replaceState`, past the router. */
    push: (state: unknown, href: string) => void;
    replace: (state: unknown, href: string) => void;
    back: () => void;
  };
  router: {
    /** The address of the page the router is showing. */
    showing: () => string;
    /** A navigation under way: the address may already be the next page's while the last one is on screen. */
    pending: () => boolean;
    navigate: (href: string, options: { replace: boolean }) => void;
  };
  /** Whether the modal may open on this page (`exploreModalAvailable`). */
  available: () => boolean;
  /** Two addresses on this origin are the same page, however each spells its escapes. */
  sameAddress: (a: string, b: string) => boolean;
  /** Told of each opening and closing. */
  onChange: (open: boolean) => void;
  /** Runs `fn` after `ms`; returns its cancel. */
  setTimer: (fn: () => void, ms: number) => () => void;
  /** Whether the guard took `?explore` off the address since the last call (`takePendingExploreOpen`). */
  takePending?: () => boolean;
}

export interface ExploreModalController {
  isOpen: () => boolean;
  request: (kind: ExploreModalRequest) => void;
  /** Close, then navigate in the app to `href`. */
  follow: (href: string) => void;
  /** A Back or Forward, before the router hears it: true when it was the modal's to answer. */
  onPop: () => boolean;
  /**
   * The page on screen changed (`pathChanged`: to another path), the router settled, or the host mounted (false). An
   * opening the guard asked for waits until the router is not between pages.
   */
  routeSettled: (pathChanged: boolean) => void;
  /** A failed load or render: closed, and its entry stepped back off. */
  close: () => void;
}

export function createExploreModalController(deps: ExploreModalControllerDeps): ExploreModalController {
  const { history, router } = deps;
  const takePending = deps.takePending ?? takePendingExploreOpen;
  let open = false;
  /** The modal's own entry is the current history entry (ours to step back from). */
  let entry = false;
  /** A Back off that entry is on its way. */
  let backing = false;
  /** What to do once the Back has landed: a link followed from the modal. True when it never landed. */
  let after: ((stillOnEntry: boolean) => void) | null = null;
  let cancelTimer: (() => void) | null = null;
  /** An opening the guard asked for while the router was still between pages: it waits for the page to land. */
  let held = false;

  const set = (next: boolean) => {
    if (open === next) return;
    open = next;
    deps.onChange(next);
  };

  const settle = (timedOut: boolean) => {
    cancelTimer?.();
    cancelTimer = null;
    backing = false;
    // A Back that never landed leaves the modal's entry current: the next close steps back off it again, and a link
    // followed meanwhile replaces it rather than stacking on it.
    const stillOnEntry = timedOut && isExploreEntry(history.state());
    entry = stillOnEntry;
    const next = after;
    after = null;
    if (next) {
      entry = false;
      next(stillOnEntry);
    }
  };

  const show = (): boolean => {
    // Not while a Back off the entry is on its way (it would land and close the modal again), nor while the router is
    // between pages (the entry would carry the next page's address over the last page).
    if (open || backing || router.pending() || !deps.available()) return false;
    if (!entry) {
      history.push(markExploreEntry(history.state()), withExploreParam(history.href()));
      entry = true;
    }
    set(true);
    return true;
  };

  const hide = (then?: (stillOnEntry: boolean) => void) => {
    set(false);
    if (then) after = then;
    if (backing) return;
    if (!entry) return settle(false);
    backing = true;
    history.back();
    cancelTimer = deps.setTimer(() => settle(true), BACK_TIMEOUT_MS);
  };

  /** Open on the entry in hand: the modal's own (marked, its address restored), or a new one over the page's. */
  const openHere = () => {
    if (!deps.available()) return;
    const state = history.state();
    if (!isExploreEntry(state)) return void show();
    if (open) return;
    history.replace(state, withExploreParam(history.href()));
    entry = true;
    set(true);
  };

  return {
    isOpen: () => open,
    request(kind) {
      if (kind === 'close' || (kind === 'toggle' && open)) {
        if (open) hide();
        return;
      }
      show();
    },
    follow(href) {
      hide((stillOnEntry) => router.navigate(href, { replace: stillOnEntry }));
    },
    onPop() {
      const showing = router.showing();
      if (isExploreEntry(history.state())) {
        // Forward onto the entry over the page on screen. One over another page is the router's (the guard takes the
        // param off, and `routeSettled` opens the modal once that page is on screen).
        if (!deps.sameAddress(withoutExploreParam(history.href()), showing)) return false;
        cancelTimer?.();
        backing = false;
        entry = true;
        set(true);
        return true;
      }
      if (!entry && !backing) return false;
      const ours = deps.sameAddress(history.href(), showing);
      // Off to another page (a jump of more than one step) is the router's; the modal closes with it.
      if (!ours) after = null;
      set(false);
      settle(false);
      return ours;
    },
    routeSettled(pathChanged) {
      if (pathChanged && (open || entry || backing)) {
        // The router moved on while the modal was open: it closes, and its entry stays under the new page.
        cancelTimer?.();
        cancelTimer = null;
        entry = false;
        backing = false;
        after = null;
        set(false);
      }
      const wanted = held || takePending();
      held = false;
      if (wanted) {
        held = router.pending();
        return held ? undefined : openHere();
      }
      // The modal's entry still on top of a page it is not open over: it becomes that page's own.
      if (!open && !entry && !router.pending() && isExploreEntry(history.state())) {
        history.replace(unmarkExploreEntry(history.state()), withoutExploreParam(history.href()));
      }
    },
    close() {
      if (open || entry) hide();
    },
  };
}
