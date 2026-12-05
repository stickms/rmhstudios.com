import { lazyRouteComponent } from '@tanstack/react-router';
import type * as GamePagePendingModule from './GamePagePending';

/**
 * The library and Steam web routes' pendingComponents, through one shared import. A route module sits in the entry
 * chunk (its pendingComponent is not split out of it), and Vite gives every `import()` written there its own preload
 * wrapper and dependency list, about 0.2 KB each; the fourteen routes naming the same module share this one instead.
 */
const load = () => import('./GamePagePending');

/** Generic in the export, so each route's pendingComponent keeps that export's own props type. */
export function gamePagePending<K extends keyof typeof GamePagePendingModule>(name: K) {
  return lazyRouteComponent(load, name);
}
