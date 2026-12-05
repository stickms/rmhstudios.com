/**
 * The world's switch (docs/world.md): `~` (lib/shortcuts/registry.ts), the `?world` address and Explore's button ask
 * for the world through this one event, and `components/world/WorldHost.tsx`, mounted once in the shell, answers it.
 * A module with no imports, so the shortcut registry and any page can reach it without loading the world.
 */
export type WorldRequest = 'toggle' | 'open' | 'close';
export const WORLD_EVENT = 'rmh:world';

export function requestWorld(kind: WorldRequest = 'toggle'): void {
  if (typeof window === 'undefined') return;
  window.dispatchEvent(new CustomEvent<WorldRequest>(WORLD_EVENT, { detail: kind }));
}

/** Whether the world can open here: never in a full-screen game or app, which owns its own keys and screen. */
export function worldAvailable(doc: Document | undefined = typeof document === 'undefined' ? undefined : document): boolean {
  if (!doc) return false;
  return !doc.documentElement.classList.contains('app-route') && doc.querySelector('#main-content') !== null;
}
