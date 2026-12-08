/**
 * The one piece of Explore's `~` modal that is in the entry (docs/flyover.md, "Explore over any page"). It is installed
 * before the router creates its history (`app/router.tsx`), so it acts before the router can read the address or hear a
 * step through the history:
 *
 * - A `popstate` listener on the window. The modal's host (`components/explore/ExploreModalHost.tsx`, a lazy chunk)
 *   hands it a handler. When the handler claims a step (onto or off the modal's own history entry, on the page the
 *   router is showing), the router never sees it, and so never loads the page again. A listener added later, even in
 *   the capture phase, runs after the router's. A post open over the 3D world
 *   (`components/world/post-panel.ts`) has entries of its own and hands a second handler the same way
 *   (`setWorldPostPopHandler`).
 * - `?explore` taken off the address, here rather than through the router, which would load every route again: on
 *   arrival (a shared link, a reload with the modal open) and on a step the handler leaves to the router (Back from
 *   another page onto the modal's entry over the page before it). The router only ever sees the page's own address,
 *   and the host opens the modal once it is mounted and the page is on screen (`takePendingExploreOpen`).
 *
 * It imports nothing: a module it imported would join the entry chunk with every export the lazy chunks use from it.
 * So the param's name and Explore's path are spelled here as well as in `lib/explore-modal.ts`.
 */

type PopHandler = (event: PopStateEvent) => boolean;

/** The parts of `window` the guard reads; a test passes its own. */
export interface GuardWindow {
  location: Pick<Location, 'pathname' | 'search' | 'hash'>;
  history: Pick<History, 'state' | 'replaceState'>;
  addEventListener: (type: 'popstate', listener: (event: PopStateEvent) => void) => void;
}

let handler: PopHandler | null = null;
let worldPostHandler: PopHandler | null = null;
let installed = false;
let pendingOpen = false;

export function setExplorePopHandler(next: PopHandler | null): void {
  handler = next;
}

/**
 * The world's post panel (docs/world.md): its steps across its own entries, claimed as Explore's are. The result lets
 * the handler go only while it is still the one set: an overlay fading out after a followed link goes after the next
 * page's own has set its handler.
 */
export function setWorldPostPopHandler(next: PopHandler): () => void {
  worldPostHandler = next;
  return () => {
    if (worldPostHandler === next) worldPostHandler = null;
  };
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
  // A full-screen game or app (prepaint stamps `html.app-route` before this runs) has no modal host to take the opening,
  // which would otherwise wait for the next site page and open there unasked. Its address is left as it is.
  if (/^\/explore\/?$/.test(pathname) || globalThis.document?.documentElement.classList.contains('app-route')) {
    return false;
  }
  const parts = search.slice(1).split('&');
  const kept = parts.filter((part) => part.split('=')[0] !== 'explore');
  if (kept.length === parts.length) return false;
  const rest = kept.join('&');
  // The browser's own method, as the modal writes its entry: the router's patched one would tell the router.
  History.prototype.replaceState.call(win.history, win.history.state, '', pathname + (rest ? `?${rest}` : '') + hash);
  return (pendingOpen = true);
}

/** Browser only (`app/router.tsx` calls it when there is a document). */
export function installExplorePopGuard(win: GuardWindow = window): void {
  if (installed) return;
  installed = true;
  stripExploreParam(win);
  win.addEventListener('popstate', (event) => {
    if (handler?.(event) || worldPostHandler?.(event)) return event.stopImmediatePropagation();
    stripExploreParam(win);
  });
}

/** Tests only: forget the installation, the handler and the pending opening. */
export function resetExplorePopGuard(): void {
  installed = false;
  handler = null;
  worldPostHandler = null;
  pendingOpen = false;
}
