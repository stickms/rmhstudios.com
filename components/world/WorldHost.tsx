import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useRouter } from '@tanstack/react-router';
import { whenIdle } from '@/lib/shared/platform';
import { shouldSpeculate } from '@/lib/network-quality';
import { orFallback } from '@/lib/errors/settle';
import { toast } from '@/lib/toast';
import { armsOnArrival, asksOnArrival, deviceCarries, deviceTraits, worldClosed, type WorldEnv } from '@/lib/world/where';
import { WORLD_EVENT, worldAvailable, worldStill, type WorldRequest } from '@/lib/world/open';
import { useRenderedPathname } from '@/components/shell/shell-router-state';
import { SilentErrorBoundary } from '@/components/errors/SilentErrorBoundary';

const loadOverlay = () => import('./WorldOverlay');
/** Made again after a failed load: `lazy` keeps its rejection, and a fresh one lets a later opening ask again. */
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
 * A world that could not start here (no WebGL, or its code failed to load or build, whoever asked): no page is armed
 * again while this page is loaded. In memory only, so a reload tries again (ruling R22: no new storage key). An
 * explicit opening (`?world`, the button) still tries, and says so when it fails.
 */
let cannotStart = false;

/**
 * What the reader and the device allow: motion on or off (lib/world/open.ts, the one place that rule is written), and
 * whether the device can carry the world as far as it can tell before a renderer exists (memory, data saving; WebGL and
 * its texture size are checked as the engine starts). Every width is wide enough (`worldWide`).
 */
function worldEnv(): WorldEnv {
  return { still: worldStill(), carries: deviceCarries(deviceTraits(navigator)) };
}

/**
 * Arms, opens and closes the world (docs/world.md). Mounted once in the shell. The feed pages arrive flat and armed
 * (`armsOnArrival`, lib/world/where.ts): once the page is idle the world's code is fetched and the world is built out
 * of sight, and the reader's first scroll down bends the page into it, in step with the scroll. Arrival never shows
 * it. The `?world` address and the page's "Open in 3D" button (`requestWorld`, lib/world/open.ts) open it on the
 * clock, at any width (`worldAvailable`). No key opens it; `~` opens Explore over it, which first
 * closes it (`yield`). A page the reader leaves with Back is read flat for the rest of the session; scrolling back to
 * flat, following a link and closing for Explore mark nothing (closing for Explore arms the page again). The home
 * page also preloads Explore's route when idle. Closing plays the opening backwards first; following a link fades
 * the world out over the page it went to; moving to another page otherwise closes it at once.
 */
export function WorldHost() {
  const { t } = useTranslation('feed');
  const pathname = useRenderedPathname();
  const router = useRouter();
  /** The overlay is mounted: armed out of sight, or shown. Each mount is a new one (`gen`, its key). */
  const [mounted, setMounted] = useState(false);
  const [gen, setGen] = useState(0);
  /** The overlay of a followed link, fading out over the page it went to, while the new page arms its own. */
  const [departing, setDeparting] = useState<number | null>(null);
  const genRef = useRef(0);
  genRef.current = gen;
  const [armed, setArmed] = useState(false);
  const [asked, setAsked] = useState(0);
  const [still, setStill] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const mountedRef = useRef(false);
  mountedRef.current = mounted;
  const askedRef = useRef(0);
  askedRef.current = asked;
  const armedRef = useRef(false);
  armedRef.current = armed;

  const unmount = useCallback(() => {
    setMounted(false);
    setLeaving(false);
    setAsked(0);
  }, []);
  /** How the world now closing was closed: Back ('leave'), or for Explore on `~` ('yield'). */
  const closeKind = useRef<'leave' | 'yield'>('leave');
  // Back: this page is read flat for the session. Closed for Explore: nothing is marked, and a feed page arms again,
  // out of sight, so scrolling down bends it once Explore has gone.
  const closed = useCallback(() => {
    const how = closeKind.current;
    closeKind.current = 'leave';
    unmount();
    const path = window.location.pathname;
    worldClosed(how, path);
    if (how !== 'yield' || cannotStart || !worldAvailable()) return;
    const env = worldEnv();
    if (!armsOnArrival(path, window.location.search, env)) return;
    setArmed(true);
    setStill(env.still);
    setGen((g) => g + 1);
    setMounted(true);
  }, [unmount]);
  // A followed link: this overlay stays over the next page until it has faded out, and marks nothing.
  const followStart = useCallback(() => {
    setDeparting(genRef.current);
    unmount();
    worldClosed('follow', window.location.pathname);
  }, [unmount]);
  const followed = useCallback(() => setDeparting(null), []);
  // Scrolled back to flat: an armed page keeps its world out of sight for the next scroll down; a world opened on a
  // page that is not armed is let go (the button brings it back).
  const flat = useCallback(() => {
    if (!armedRef.current) unmount();
  }, [unmount]);
  const unavailable = useCallback(() => {
    cannotStart = true;
    unmount();
  }, [unmount]);
  const close = useCallback((how: 'leave' | 'yield' = 'leave') => {
    if (!mountedRef.current) return;
    closeKind.current = how;
    setLeaving(true);
  }, []);
  const back = useCallback(() => close('leave'), [close]);
  // The overlay failed to load (a stale client after a deploy, a reader gone offline) or to render, and its boundary
  // reported it: close the world and keep the page, never the route's error page. No page arms again on this page
  // load; a reader who asked for it is told in a toast, since the overlay's own panel is what failed.
  const broke = useCallback(() => {
    WorldOverlay = lazy(loadOverlay);
    const wasAsked = askedRef.current > 0;
    unavailable();
    if (wasAsked) toast.error(t('world-unavailable', { defaultValue: 'The 3D world could not open here.' }));
  }, [unavailable, t]);

  useEffect(() => {
    const on = (e: Event) => {
      const kind = (e as CustomEvent<WorldRequest>).detail;
      if (kind === 'close' || kind === 'yield') return close(kind === 'yield' ? 'yield' : 'leave');
      // `~` over a post open over the world: the overlay closes the post, then asks to yield (WorldOverlay).
      if (kind === 'explore') return;
      if (!worldAvailable()) return;
      const env = worldEnv();
      setStill(env.still);
      if (!mountedRef.current) {
        setArmed(armsOnArrival(window.location.pathname, window.location.search, env));
        setGen((g) => g + 1);
      }
      setLeaving(false);
      setMounted(true);
      setAsked((n) => n + 1);
    };
    window.addEventListener(WORLD_EVENT, on);
    return () => window.removeEventListener(WORLD_EVENT, on);
  }, [close]);

  // Once the page is idle, fetch the world and, from the home page, Explore itself (its data and chunk), so the way
  // into Explore never waits on the network. Only where the world would arm, and never on a thin link.
  useEffect(() => {
    const env = worldEnv();
    if (!env.carries || env.still || !shouldSpeculate()) return;
    return whenIdle(() => {
      void orFallback(warmWorld(), null, { source: 'world:warm' });
      if (pathname === '/') {
        void orFallback(router.preloadRoute({ to: '/explore', search: { q: '', tab: 'top' } }), null, {
          source: 'world:preload-explore',
        });
      }
    }, 3000);
  }, [pathname, router]);

  // On arrival at a page: a feed page arms (lib/world/where.ts), once the page has painted and gone idle, so arrival
  // itself does nothing: the world's code is fetched and the overlay builds the world out of sight in idle slices.
  // `?world` opens on the clock as soon as the code is here. Code that did not arrive arms nothing, now or on the next
  // page; `?world` still tries, and the boundary tells.
  useEffect(() => {
    unmount();
    const env = worldEnv();
    const search = window.location.search;
    const ask = asksOnArrival(search);
    const arm = armsOnArrival(pathname, search, env) && !cannotStart;
    if (!ask && !arm) return;
    let cancelled = false;
    const go = () => {
      void orFallback(
        warmWorld().then(() => true),
        false,
        { source: 'world:warm' },
      ).then((ready) => {
        if (cancelled || !worldAvailable()) return;
        if (!ready && !ask) {
          cannotStart = true;
          return;
        }
        setArmed(arm);
        setStill(env.still);
        setAsked(ask ? 1 : 0);
        setGen((g) => g + 1);
        setMounted(true);
      });
    };
    const unidle = ask ? (go(), () => {}) : whenIdle(go, 2000);
    return () => {
      cancelled = true;
      unidle();
    };
  }, [pathname, unmount]);

  if (!mounted && departing === null) return null;
  // Keyed by mount, in one list, so the overlay of a followed link keeps its world while it fades out beside the next
  // page's armed one.
  const overlays = [];
  if (departing !== null) {
    overlays.push(
      <WorldOverlay
        key={departing}
        armed={false}
        asked={0}
        still={still}
        leaving={false}
        onLeave={followed}
        onClosed={followed}
        onFollowStart={() => {}}
        onFollowed={followed}
        onFlat={followed}
        onUnavailable={followed}
      />,
    );
  }
  if (mounted && gen !== departing) {
    overlays.push(
      <WorldOverlay
        key={gen}
        armed={armed}
        asked={asked}
        still={still}
        leaving={leaving}
        onLeave={back}
        onClosed={closed}
        onFollowStart={followStart}
        onFollowed={followed}
        onFlat={flat}
        onUnavailable={unavailable}
      />,
    );
  }
  return (
    <SilentErrorBoundary label="world" onError={broke}>
      <Suspense fallback={null}>{overlays}</Suspense>
    </SilentErrorBoundary>
  );
}
