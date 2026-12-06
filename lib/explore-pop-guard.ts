/**
 * The one piece of Explore's `~` modal that is in the entry (docs/flyover.md, "Explore over any page"): a `popstate`
 * listener on the window, installed before the router creates its history (`app/router.tsx`), so it hears Back and
 * Forward first. The modal's host (`components/explore/ExploreModalHost.tsx`, a lazy chunk) hands it a handler; when
 * the handler claims a step (onto or off the modal's own history entry, on the page the router is showing), the router
 * never sees it, and so never loads the page again. Without a handler it does nothing. A listener added later, even in
 * the capture phase, runs after the router's.
 */
type PopHandler = (event: PopStateEvent) => boolean;

let handler: PopHandler | null = null;
let installed = false;

export function setExplorePopHandler(next: PopHandler | null): void {
  handler = next;
}

export function installExplorePopGuard(): void {
  if (installed || typeof window === 'undefined') return;
  installed = true;
  window.addEventListener('popstate', (event) => {
    if (handler?.(event)) event.stopImmediatePropagation();
  });
}
