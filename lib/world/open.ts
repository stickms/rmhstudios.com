/**
 * The world's switch (docs/world.md): the "Open in 3D" button asks for the world through this one event, and
 * `components/world/WorldHost.tsx`, mounted once in the shell, answers it. No key opens or closes the world (owner,
 * 2026-12-06: "no dont use those keybinds"): an armed page bends into it as the reader scrolls. A module with no
 * imports, so any page can reach it without loading the world.
 */
export type WorldRequest = 'open' | 'close';
export const WORLD_EVENT = 'rmh:world';

/** The narrowest window the world opens on: none on phones or narrow windows. */
export const WORLD_MIN_WIDTH = '(min-width: 1024px)';

export function requestWorld(kind: WorldRequest = 'open'): void {
  if (typeof window === 'undefined') return;
  window.dispatchEvent(new CustomEvent<WorldRequest>(WORLD_EVENT, { detail: kind }));
}

/**
 * Whether the world can open here: never in a full-screen game or app, which owns its own keys and screen, and never
 * on a window under 1024px wide. A document without a window to ask (a test's fake) counts as wide.
 */
export function worldAvailable(doc: Document | undefined = typeof document === 'undefined' ? undefined : document): boolean {
  if (!doc) return false;
  if (doc.documentElement.classList.contains('app-route') || doc.querySelector('#main-content') === null) return false;
  return doc.defaultView?.matchMedia?.(WORLD_MIN_WIDTH).matches ?? true;
}

/** Whether the world is open now: `WorldOverlay` sets `data-world="open"` on `<html>` for as long as it is. */
export function worldIsOpen(): boolean {
  return typeof document !== 'undefined' && document.documentElement.getAttribute('data-world') === 'open';
}

/** Call `onChange` whenever the world opens or closes; returns the unsubscribe (for `useSyncExternalStore`). */
export function onWorldOpenChange(onChange: () => void): () => void {
  if (typeof document === 'undefined' || typeof MutationObserver === 'undefined') return () => {};
  const mo = new MutationObserver(onChange);
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-world'] });
  return () => mo.disconnect();
}
