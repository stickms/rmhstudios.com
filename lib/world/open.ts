/**
 * The world's switch (docs/world.md): the "Open in 3D" button asks for the world through this one event, and
 * `components/world/WorldHost.tsx`, mounted once in the shell, answers it. No key opens the world (owner, 2026-12-06:
 * "no dont use those keybinds"): an armed page bends into it as the reader scrolls. `~` opens Explore over it, which
 * first closes the world (`yield`) without marking the page flat. A module with no imports, so any page can reach it
 * without loading the world.
 */

/**
 * `open` and `close` (Back); `yield` closes it for something else that opens over the page (Explore on `~`), and marks
 * nothing, as following a link does. `explore` is `~` over a post open over the world: the post closes first (its
 * history entries stepped back off), then the world yields and Explore opens.
 */
export type WorldRequest = 'open' | 'close' | 'yield' | 'explore';
export const WORLD_EVENT = 'rmh:world';

export function requestWorld(kind: WorldRequest = 'open'): void {
  if (typeof window === 'undefined') return;
  window.dispatchEvent(new CustomEvent<WorldRequest>(WORLD_EVENT, { detail: kind }));
}

const docNow = () => (typeof document === 'undefined' ? undefined : document);

/**
 * The one width rule: every check of whether the window is wide enough asks this. Every width is (owner, 2026-12-06:
 * "ensure the 3d works fully on mobile"); what a phone cannot carry is `deviceCarries` (where.ts), asked by the host.
 */
export function worldWide(): boolean {
  return true;
}

/** Whether motion is off for the world: reduced motion, or the flyover setting off (Globe motion Still sets it too). */
export function worldStill(doc: Document | undefined = docNow()): boolean {
  if (!doc) return false;
  if (doc.documentElement.getAttribute('data-flyover') === 'off') return true;
  return doc.defaultView?.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
}

/**
 * Whether the world can open here: on any site page with a main column, at every width (`worldWide`), and never in a
 * full-screen game or app, which owns its own keys and screen.
 */
export function worldAvailable(doc: Document | undefined = docNow()): boolean {
  if (!doc) return false;
  if (doc.documentElement.classList.contains('app-route') || doc.querySelector('#main-content') === null) return false;
  return worldWide();
}

/**
 * Whether an armed page may bend into the world now: it can open here (`worldAvailable`) and motion is on. Asked at
 * every first scroll, not only on arrival, since the window, reduced motion, the flyover setting and Globe motion can
 * all change while a page stays armed.
 */
export function armableNow(doc: Document | undefined = docNow()): boolean {
  return worldAvailable(doc) && !worldStill(doc);
}

/** Whether the world is open now: `WorldOverlay` sets `data-world="open"` on `<html>` for as long as it is. */
export function worldIsOpen(): boolean {
  return typeof document !== 'undefined' && document.documentElement.getAttribute('data-world') === 'open';
}

/** `<html data-world-post="open">` while a post is open over the world (components/world/WorldPost.tsx). */
export const WORLD_POST_ATTR = 'data-world-post';

/** Whether a post is open over the world now. */
export function worldPostIsOpen(): boolean {
  return typeof document !== 'undefined' && document.documentElement.getAttribute(WORLD_POST_ATTR) === 'open';
}

/** Call `onChange` whenever the world opens or closes; returns the unsubscribe (for `useSyncExternalStore`). */
export function onWorldOpenChange(onChange: () => void): () => void {
  if (typeof document === 'undefined' || typeof MutationObserver === 'undefined') return () => {};
  const mo = new MutationObserver(onChange);
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-world'] });
  return () => mo.disconnect();
}
