import { Component, lazy, Suspense, useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useRouter } from '@tanstack/react-router';
import { whenIdle } from '@/lib/shared/platform';
import { shouldSpeculate } from '@/lib/network-quality';
import { orFallback } from '@/lib/errors/settle';
import { reportClientError } from '@/lib/client-errors';
import { toast } from '@/lib/toast';
import { opensOnArrival, worldClosed } from '@/lib/world/where';
import { WORLD_EVENT, WORLD_MIN_WIDTH, worldAvailable, type WorldRequest } from '@/lib/world/open';
import { useRenderedPathname } from '@/components/shell/shell-router-state';

const loadOverlay = () => import('./WorldOverlay');
/** Made again after a failed load: `lazy` keeps its rejection, so a later opening would fail without fetching. */
let WorldOverlay = lazy(loadOverlay);

let warming: Promise<unknown> | null = null;
/** Fetch the overlay, the engine and three.js once, so an opening has nothing left to download. */
function warmWorld(): Promise<unknown> {
  warming ??= Promise.all([loadOverlay(), import('./engine')]).catch((err: unknown) => {
    warming = null;
    throw err;
  });
  return warming;
}

/**
 * A world that could not start here (no WebGL, or its code failed to load, whoever asked): it does not open by itself
 * again while this page is loaded. In memory only, so a reload tries again (ruling R22: no new storage key). An
 * explicit opening (`~`, `?world`, the button) still tries, and says so when it fails.
 */
let cannotStart = false;

/**
 * Catches the overlay failing to load (a stale client after a deploy, a reader gone offline) or to render, so the
 * world closes and the flat page stays: without it the throw reaches the route's error page. Renders nothing once it
 * has caught; the host reports the error and closes, which unmounts it.
 */
export class WorldBoundary extends Component<
  { onError: (error: unknown) => void; children: ReactNode },
  { failed: boolean }
> {
  state = { failed: false };

  static getDerivedStateFromError(): { failed: boolean } {
    return { failed: true };
  }

  componentDidCatch(error: unknown) {
    this.props.onError(error);
  }

  render() {
    return this.state.failed ? null : this.props.children;
  }
}

/** What the window allows: a wide one, with motion on or off. */
function worldEnv(): { wide: boolean; still: boolean } {
  const root = document.documentElement;
  const wide = window.matchMedia(WORLD_MIN_WIDTH).matches;
  const still =
    root.getAttribute('data-flyover') === 'off' || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  return { wide, still };
}

/**
 * Opens and closes the world (docs/world.md). Mounted once in the shell, it opens on arrival at the feed pages
 * (`opensOnArrival`, lib/world/where.ts) and otherwise renders nothing until it is asked: `~`, the `?world` address, or
 * the page's button, which all go through `requestWorld` (lib/world/open.ts), and none of which opens it on a window
 * under 1024px (`worldAvailable`). A page the reader leaves with Back,
 * Escape or `~` is read flat for the rest of the session; following a link out of the world marks nothing. The world
 * itself (three.js and the overlay) is fetched once the first page is idle, on a wide window with motion on and a
 * connection fit to speculate, and the home page preloads Explore's route alongside. Closing plays the opening backwards first; moving to another page closes
 * it at once.
 */
export function WorldHost() {
  const { t } = useTranslation('feed');
  const pathname = useRenderedPathname();
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const autoRef = useRef(false);
  const openRef = useRef(false);
  openRef.current = open;

  // A world that opened on arrival and then followed a link reads nothing flat; only Back, Escape and `~` do.
  const followedRef = useRef(false);
  const closed = useCallback(() => {
    setOpen(false);
    setLeaving(false);
    worldClosed(followedRef.current ? 'follow' : 'leave', window.location.pathname);
    followedRef.current = false;
  }, []);
  const followed = useCallback(() => {
    followedRef.current = true;
    closed();
  }, [closed]);
  const unavailable = useCallback(() => {
    cannotStart = true;
    followed();
  }, [followed]);
  const close = useCallback(() => {
    if (openRef.current) setLeaving(true);
  }, []);
  // The overlay failed to load or render: close it and keep the page. It does not open by itself again on this page
  // load; a reader who asked for it is told in a toast, since the overlay's own panel is what failed.
  const broke = useCallback(
    (error: unknown) => {
      reportClientError(error, { source: 'world:overlay' });
      WorldOverlay = lazy(loadOverlay);
      const asked = !autoRef.current;
      unavailable();
      if (asked) toast.error(t('world-unavailable', { defaultValue: 'The 3D world could not open here.' }));
    },
    [unavailable, t],
  );

  useEffect(() => {
    const on = (e: Event) => {
      const kind = (e as CustomEvent<WorldRequest>).detail;
      if (kind === 'close') return close();
      if (!worldAvailable()) return;
      if (kind === 'toggle' && openRef.current) close();
      else {
        autoRef.current = false;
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
    const env = worldEnv();
    if (!env.wide || env.still || !shouldSpeculate()) return;
    return whenIdle(() => {
      void orFallback(warmWorld(), null, { source: 'world:warm' });
      if (pathname === '/') {
        void orFallback(router.preloadRoute({ to: '/explore', search: { q: '', tab: 'top' } }), null, {
          source: 'world:preload-explore',
        });
      }
    }, 3000);
  }, [pathname, router]);

  // On arrival at a page: `?world` opens it anywhere; the feed pages open in it by default (lib/world/where.ts).
  useEffect(() => {
    setOpen(false);
    setLeaving(false);
    followedRef.current = false;
    const search = window.location.search;
    if (!opensOnArrival(pathname, search, worldEnv())) return;
    // Only the arrival rule opens quietly; an explicit `?world` shows the failure panel on a page with nothing in it,
    // or where the world cannot start.
    const byRule = !new URLSearchParams(search).has('world');
    if (byRule && cannotStart) return;
    // As soon as the world's code is here, after this commit (a task later), so the world is built from the page as it
    // is shown: reading the page measures it, which lays it out. Warmed ahead, there is nothing to wait for. Code that
    // did not arrive opens nothing by itself, now or on the next page; `?world` still tries, and the boundary tells.
    let cancelled = false;
    let id = 0;
    void orFallback(
      warmWorld().then(() => true),
      false,
      { source: 'world:warm' },
    ).then((ready) => {
      if (cancelled) return;
      if (!ready && byRule) {
        cannotStart = true;
        return;
      }
      id = window.setTimeout(() => {
        if (!worldAvailable()) return;
        autoRef.current = byRule;
        setOpen(true);
      }, 0);
    });
    return () => {
      cancelled = true;
      window.clearTimeout(id);
    };
  }, [pathname]);

  if (!open) return null;
  return (
    <WorldBoundary onError={broke}>
      <Suspense fallback={null}>
        <WorldOverlay
          leaving={leaving}
          auto={autoRef.current}
          onLeave={close}
          onClosed={closed}
          onFollowed={followed}
          onUnavailable={unavailable}
        />
      </Suspense>
    </WorldBoundary>
  );
}
