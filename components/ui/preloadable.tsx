import { lazy, useState, type ComponentType } from 'react';

/**
 * `lazy()` for a component that is warmed before it is needed: a dialog opened by a press, a panel opened by a tab.
 *
 * A plain `lazy()` suspends on its first render even when its chunk is already in the module cache (it cannot know the
 * promise has settled), and React 19 throttles the reveal of a boundary's content for 300 ms after its fallback
 * commits. So a dialog whose code was preloaded on idle still opened 300 ms after the press, with nothing on screen in
 * between: measured on the composer, 313 ms from click to dialog, every time.
 *
 * This keeps the module once it has loaded and renders it directly, with no suspension. Each mount decides once
 * (`useState`), so an instance that mounted lazily stays lazy and never remounts, losing its state, when the chunk
 * lands under it. `preload()` starts the load and is safe to call any number of times; a failed load is forgotten so
 * the next call tries again. `isLoaded()` says whether a mount now would render directly, so a caller can show it in an
 * urgent update rather than a transition.
 */
export function preloadable<P extends object>(load: () => Promise<{ default: ComponentType<P> }>) {
  let loaded: ComponentType<P> | null = null;
  let pending: Promise<{ default: ComponentType<P> }> | null = null;

  const preload = () => {
    if (!pending) {
      pending = load().then((m) => {
        loaded = m.default;
        return m;
      });
      pending.catch(() => {
        pending = null;
      });
    }
    return pending;
  };

  const Lazy = lazy(preload);

  function Preloadable(props: P) {
    const [Direct] = useState(() => loaded);
    return Direct ? <Direct {...props} /> : <Lazy {...props} />;
  }

  return Object.assign(Preloadable, { preload, isLoaded: () => loaded !== null });
}
