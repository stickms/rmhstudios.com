import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { readString, writeString } from '@/lib/core/persist';
import { WORLD_EVENT, worldAvailable, type WorldRequest } from '@/lib/world/open';
import { useRenderedPathname } from '@/components/shell/shell-router-state';

const WorldOverlay = lazy(() => import('./WorldOverlay'));

/** Explore remembers, for the session, that the reader chose the search view over the world. */
const EXPLORE_VIEW = 'rmh-world-explore';

/**
 * Opens and closes the world (docs/world.md). Mounted once in the shell, it renders nothing until it is asked: `~`,
 * the `?world` address, or Explore's button, which all go through `requestWorld` (lib/world/open.ts). Explore opens in
 * the world on a wide window unless the reader has gone back to its search view this session, or motion is off. The
 * world itself (three.js and the overlay) loads only when it opens. Moving to another page closes it.
 */
export function WorldHost() {
  const pathname = useRenderedPathname();
  const [open, setOpen] = useState(false);
  const openRef = useRef(false);
  openRef.current = open;

  const close = useCallback(() => {
    setOpen(false);
    if (window.location.pathname === '/explore') writeString(EXPLORE_VIEW, 'search', { storage: 'session' });
  }, []);

  useEffect(() => {
    const on = (e: Event) => {
      const kind = (e as CustomEvent<WorldRequest>).detail;
      if (kind === 'close') return close();
      if (!worldAvailable()) return;
      if (kind === 'toggle' && openRef.current) close();
      else setOpen(true);
    };
    window.addEventListener(WORLD_EVENT, on);
    return () => window.removeEventListener(WORLD_EVENT, on);
  }, [close]);

  // On arrival at a page: `?world` opens it anywhere; Explore opens in it by default.
  useEffect(() => {
    setOpen(false);
    const params = new URLSearchParams(window.location.search);
    const root = document.documentElement;
    const wide = window.matchMedia('(min-width: 1024px)').matches;
    const still = root.getAttribute('data-flyover') === 'off' || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const explore =
      pathname === '/explore' && !params.get('q') && wide && !still && readString(EXPLORE_VIEW, { storage: 'session' }) !== 'search';
    if (!(params.has('world') || explore)) return;
    // After the page has laid out, so the world is built from the page as it is shown.
    const id = window.setTimeout(() => worldAvailable() && setOpen(true), 400);
    return () => window.clearTimeout(id);
  }, [pathname]);

  if (!open) return null;
  return (
    <Suspense fallback={null}>
      <WorldOverlay onClose={close} />
    </Suspense>
  );
}
