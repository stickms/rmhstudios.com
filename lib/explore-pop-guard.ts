/**
 * The one piece of Explore's `~` modal that is in the entry (docs/flyover.md, "Explore over any page"). It is installed
 * before the router creates its history (`app/router.tsx`), so it acts before the router can read the address or hear a
 * step through the history:
 *
 * - A `popstate` listener on the window. The modal's host (`components/explore/ExploreModalHost.tsx`, a lazy chunk)
 *   hands it a handler. When the handler claims a step (onto or off the modal's own history entry, on the page the
 *   router is showing), the router never sees it, and so never loads the page again. A listener added later, even in
 *   the capture phase, runs after the router's.
 * - `?explore` taken off the address, here rather than through the router, which would load every route again: on
 *   arrival (a shared link, a reload with the modal open) and on a step the handler leaves to the router (Back from
 *   another page onto the modal's entry over the page before it). The router only ever sees the page's own address,
 *   and the host opens the modal once it is mounted and the page is on screen (`takePendingExploreOpen`).
 */
import { EXPLORE_PARAM, isExplorePath } from '@/lib/explore-modal';

type PopHandler = (event: PopStateEvent) => boolean;

/** The parts of `window` the guard reads; a test passes its own. */
export interface GuardWindow {
  location: Pick<Location, 'pathname' | 'search' | 'hash'>;
  history: Pick<History, 'state' | 'replaceState'>;
  addEventListener: (type: 'popstate', listener: (event: PopStateEvent) => void) => void;
}

let handler: PopHandler | null = null;
let installed = false;
let pendingOpen = false;

export function setExplorePopHandler(next: PopHandler | null): void {
  handler = next;
}

/** Whether the address came with `?explore` since the host last asked; asking clears it. */
export function takePendingExploreOpen(): boolean {
  const pending = pendingOpen;
  pendingOpen = false;
  return pending;
}

/**
 * Take `?explore` off the current address in place, keeping `history.state` (and so the router's keys, and the modal's
 * mark on its own entry), and note that the modal should open. Never on Explore's own page or a full-screen app. The
 * `explore` key is matched with or without a value (the param is reserved); every other param keeps its spelling.
 */
export function stripExploreParam(win: GuardWindow): boolean {
  const { pathname, search, hash } = win.location;
  if (!search || isExplorePath(pathname)) return false;
  // A full-screen game or app (prepaint stamps `html.app-route` before this runs) has no modal host to take the opening,
  // which would otherwise wait for the next site page and open there unasked. Its address is left as it is.
  if (globalThis.document?.documentElement.classList.contains('app-route')) return false;
  const parts = search.slice(1).split('&').filter(Boolean);
  const kept = parts.filter((part) => part.split('=')[0] !== EXPLORE_PARAM);
  if (kept.length === parts.length) return false;
  // The browser's own method, as the modal writes its entry: the router's patched one would tell the router.
  const replace =
    (globalThis as { History?: typeof History }).History?.prototype.replaceState ?? win.history.replaceState;
  replace.call(win.history, win.history.state, '', `${pathname}${kept.length ? `?${kept.join('&')}` : ''}${hash}`);
  pendingOpen = true;
  return true;
}

export function installExplorePopGuard(
  win: GuardWindow | undefined = typeof window === 'undefined' ? undefined : window,
): void {
  if (installed || !win) return;
  installed = true;
  stripExploreParam(win);
  win.addEventListener('popstate', (event) => {
    if (handler?.(event)) return event.stopImmediatePropagation();
    stripExploreParam(win);
  });
}

/** Tests only: forget the installation, the handler and the pending opening. */
export function resetExplorePopGuard(): void {
  installed = false;
  handler = null;
  pendingOpen = false;
}
