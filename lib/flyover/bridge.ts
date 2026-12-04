/**
 * The bridge between the site and the flyover engine (Sprint 16 Wave 0, complete and frozen; plan §Engine API).
 *
 * On the critical path (imported by `components/flyover/install.ts`), so it is a `Map` of listeners and nothing else:
 * no DOM events, no imports, under 300 B minified. `Providers`, `GlobeNav` and the settings row raise events whether or
 * not the engine has loaded; a listener registered later simply hears the next one.
 *
 * In (the site raises): `theme`, `globe` (the globe opened or closed), `setting`, `route`, `invalidate` (a windowed
 * list changed its rendered range, V-8), `toggle-page` (Shift + ~). Out (the engine raises): `state` (the
 * `FlyoverState`), `transition` (the progress), and `globe-kick` (a `dy` in px, which `GlobeNav` forwards to its
 * mounted view, V-7).
 */
export type FlyoverEvent =
  'theme' | 'globe' | 'globe-kick' | 'setting' | 'route' | 'invalidate' | 'toggle-page' | 'state' | 'transition';

export type FlyoverListener = (detail?: unknown) => void;

const listeners = new Map<FlyoverEvent, Set<FlyoverListener>>();

/** Raise `ev` with an optional detail. Each listener is called once, in registration order. */
export function emitFlyover(ev: FlyoverEvent, detail?: unknown): void {
  const set = listeners.get(ev);
  if (set) for (const fn of [...set]) fn(detail);
}

/** Listen for `ev`; returns the function that stops listening. */
export function onFlyover(ev: FlyoverEvent, fn: FlyoverListener): () => void {
  let set = listeners.get(ev);
  if (!set) listeners.set(ev, (set = new Set()));
  set.add(fn);
  return () => {
    set.delete(fn);
  };
}
