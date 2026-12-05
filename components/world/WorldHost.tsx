import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { useRouter } from '@tanstack/react-router';
import { readString, writeString } from '@/lib/core/persist';
import { whenIdle } from '@/lib/shared/platform';
import { shouldSpeculate } from '@/lib/network-quality';
import { orFallback } from '@/lib/errors/settle';
import { WORLD_EVENT, worldAvailable, type WorldRequest } from '@/lib/world/open';
import { useRenderedPathname } from '@/components/shell/shell-router-state';

const loadOverlay = () => import('./WorldOverlay');
const WorldOverlay = lazy(loadOverlay);

let warming: Promise<unknown> | null = null;
/** Fetch the overlay, the engine and three.js once, so an opening has nothing left to download. */
function warmWorld(): Promise<unknown> {
  warming ??= Promise.all([loadOverlay(), import('./engine')]).catch((err: unknown) => {
    warming = null;
    throw err;
  });
  return warming;
}

/** Whether the world may open by itself here: a wide window with motion on. */
function worldWelcome(): boolean {
  const root = document.documentElement;
  const wide = window.matchMedia('(min-width: 1024px)').matches;
  const still =
    root.getAttribute('data-flyover') === 'off' || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  return wide && !still;
}

/** Explore remembers, for the session, that the reader chose the search view over the world. */
const EXPLORE_VIEW = 'rmh-world-explore';

/**
 * Opens and closes the world (docs/world.md). Mounted once in the shell, it renders nothing until it is asked: `~`,
 * the `?world` address, or Explore's button, which all go through `requestWorld` (lib/world/open.ts). Explore opens in
 * the world on a wide window unless the reader has gone back to its search view this session, or motion is off. The
 * world itself (three.js and the overlay) is fetched once the first page is idle, on a wide window with motion on and
 * a connection fit to speculate, and the home page preloads Explore's route alongside, so going to Explore shows the
 * world with no wait, as the edition's does. Closing plays the opening backwards first; moving to another page closes
 * it at once.
 */
export function WorldHost() {
  const pathname = useRenderedPathname();
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const openRef = useRef(false);
  openRef.current = open;

  const closed = useCallback(() => {
    setOpen(false);
    setLeaving(false);
    if (window.location.pathname === '/explore') writeString(EXPLORE_VIEW, 'search', { storage: 'session' });
  }, []);
  const close = useCallback(() => {
    if (openRef.current) setLeaving(true);
  }, []);

  useEffect(() => {
    const on = (e: Event) => {
      const kind = (e as CustomEvent<WorldRequest>).detail;
      if (kind === 'close') return close();
      if (!worldAvailable()) return;
      if (kind === 'toggle' && openRef.current) close();
      else {
        setLeaving(false);
        setOpen(true);
      }
    };
    window.addEventListener(WORLD_EVENT, on);
    return () => window.removeEventListener(WORLD_EVENT, on);
  }, [close]);

  // Once the page is idle, fetch the world and, from the home page, Explore itself (its data and chunk), so the way
  // into Explore never waits on the network. Only where the world would open by itself, and never on a thin link.
  useEffect(() => {
    if (!worldWelcome() || !shouldSpeculate()) return;
    return whenIdle(() => {
      void orFallback(warmWorld(), null, { source: 'world:warm' });
      if (pathname === '/') {
        void orFallback(router.preloadRoute({ to: '/explore', search: { q: '', tab: 'top' } }), null, {
          source: 'world:preload-explore',
        });
      }
    }, 3000);
  }, [pathname, router]);

  // On arrival at a page: `?world` opens it anywhere; Explore opens in it by default.
  useEffect(() => {
    setOpen(false);
    setLeaving(false);
    const params = new URLSearchParams(window.location.search);
    const explore =
      pathname === '/explore' &&
      !params.get('q') &&
      worldWelcome() &&
      readString(EXPLORE_VIEW, { storage: 'session' }) !== 'search';
    if (!(params.has('world') || explore)) return;
    // As soon as the world's code is here, after this commit (a task later), so the world is built from the page as it
    // is shown: reading the page measures it, which lays it out. Warmed ahead, there is nothing to wait for.
    let cancelled = false;
    let id = 0;
    void orFallback(warmWorld(), null, { source: 'world:warm' }).then(() => {
      if (!cancelled) id = window.setTimeout(() => worldAvailable() && setOpen(true), 0);
    });
    return () => {
      cancelled = true;
      window.clearTimeout(id);
    };
  }, [pathname]);

  if (!open) return null;
  return (
    <Suspense fallback={null}>
      <WorldOverlay leaving={leaving} onLeave={close} onClosed={closed} />
    </Suspense>
  );
}
