/**
 * A place or page whose code is fetched when its route is first reached, so it stays out of the client entry. A route
 * uses this in place of the router's `lazyRouteComponent`: that one suspends with `use()` on a shared promise and
 * React reports a misuse (in development) when two renders race for the same chunk, which they do when the reader
 * travels between places faster than a chunk arrives. `React.lazy` is the plain form of the same thing; the router's
 * own boundary holds the page while it comes. `preload` is what the router calls when the pointer rests on a link.
 */
import { lazy, type ComponentType, type LazyExoticComponent } from 'react';

export function lazyPlace<P extends object = Record<string, never>>(
  load: () => Promise<{ default: ComponentType<P> }>,
): LazyExoticComponent<ComponentType<P>> & { preload: () => Promise<void> } {
  return Object.assign(lazy(load), { preload: () => load().then(() => undefined) });
}
