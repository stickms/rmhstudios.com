/**
 * Mounts the idle takeover. It rides in the shell mounts chunk (every hydrated route), and on a page that does not
 * take part (idle/routes.ts) it adds no listener and starts no timer. Where it does take part it only listens:
 * activity records a timestamp and, if a takeover is running, tells the controller to return the page, one timer
 * wakes at the preparation lead, and nothing else runs (and nothing heavy is imported) until the visitor has been
 * still that long and the preconditions pass.
 */
import { useRouterState } from '@tanstack/react-router';
import { useEffect, useRef } from 'react';
import { IDLE_PREP_AT_MS } from '../engine/constants';
import { idleAllowedByPref, idlePreconditionsOk } from './preconditions';
import { idleRouteAllowed } from './routes';
import type { IdleController } from './types';

// Any of these ends the idle period and, if a takeover is running, returns the page.
const ACTIVITY_EVENTS = [
  'pointermove',
  'pointerdown',
  'pointerup',
  'keydown',
  'keyup',
  'wheel',
  'touchstart',
  'touchmove',
  'input',
  'compositionupdate',
  'focusin',
  // The window itself gaining focus; focusin covers elements but not the window.
  'focus',
  'scroll',
] as const;

const LISTEN = { passive: true, capture: true } as const;

// Keys that scroll the document. While a takeover shows they mosh it (through the scroll they cause) instead of
// returning the page.
const SCROLL_KEYS = new Set([
  'ArrowUp',
  'ArrowDown',
  'ArrowLeft',
  'ArrowRight',
  'PageUp',
  'PageDown',
  'Home',
  'End',
  ' ',
]);

function isEditable(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
}

/**
 * Whether this input may be the start of a scroll, which during a takeover moshes it rather than returning the page
 * (spec 8.4): a wheel, a finger going down or moving (a tap still returns the page on `pointerup`), a scroll key.
 */
function scrollGesture(e: Event): boolean {
  switch (e.type) {
    case 'wheel':
    case 'touchstart':
    case 'touchmove':
      return true;
    case 'pointerdown':
    case 'pointermove':
      return (e as PointerEvent).pointerType === 'touch';
    case 'keydown':
    case 'keyup': {
      const k = e as KeyboardEvent;
      return SCROLL_KEYS.has(k.key) && !k.ctrlKey && !k.metaKey && !k.altKey && !isEditable(k.target);
    }
    default:
      return false;
  }
}

/** A scroll of the document itself, not of a box inside it. */
function documentScroll(e: Event): boolean {
  return e.target === document || e.target === document.documentElement || e.target === document.body;
}

export default function IdleMjifyMount() {
  const interruptRef = useRef<() => void>(() => {});
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const inSiteShell = useRouterState({ select: (s) => s.matches.some((m) => m.routeId === '/_site') });
  const allowed = idleRouteAllowed(pathname, inSiteShell);

  useEffect(() => {
    if (!allowed) return;
    let lastActivity = performance.now();
    let timer: number | null = null;
    let controller: IdleController | null = null;
    let loading = false;
    let disposed = false;
    let screenX = Number.NaN;
    let screenY = Number.NaN;

    const schedule = (ms: number) => {
      if (timer !== null) window.clearTimeout(timer);
      timer = window.setTimeout(fire, ms);
    };

    const rearm = () => {
      lastActivity = performance.now();
      schedule(IDLE_PREP_AT_MS);
    };

    async function fire() {
      timer = null;
      if (disposed || loading) return;
      const idleFor = performance.now() - lastActivity;
      if (idleFor < IDLE_PREP_AT_MS) {
        schedule(IDLE_PREP_AT_MS - idleFor);
        return;
      }
      if (!idleAllowedByPref() || !idlePreconditionsOk()) {
        rearm();
        return;
      }
      if (!controller) {
        loading = true;
        try {
          const [{ createIdleController }, { createIdleEngine }] = await Promise.all([
            import('./controller'),
            import('./overlay'),
          ]);
          if (disposed) return;
          controller = createIdleController(createIdleEngine(), {
            now: () => performance.now(),
            setTimeout: (fn, ms) => window.setTimeout(fn, ms),
            clearTimeout: (id) => window.clearTimeout(id),
            preconditionsOk: idlePreconditionsOk,
          });
          controller.onArmed = rearm;
        } catch (err) {
          // eslint-disable-next-line no-console -- a declined takeover is routine; one debug line, never an error
          console.debug('idle takeover could not load', err);
          return;
        } finally {
          loading = false;
        }
        // Input that arrived while the modules loaded still counts.
        const idleNow = performance.now() - lastActivity;
        if (idleNow < IDLE_PREP_AT_MS) {
          schedule(IDLE_PREP_AT_MS - idleNow);
          return;
        }
      }
      controller.begin(lastActivity);
    }

    // The visitor did something: the idle period starts over and a running takeover returns the page.
    const touch = () => {
      lastActivity = performance.now();
      controller?.activity();
    };

    const showing = () => {
      const state = controller?.state;
      return state === 'morph' || state === 'settled' || state === 'mosh';
    };

    const onActivity = (e: Event) => {
      if (e.type === 'scroll' && documentScroll(e)) {
        lastActivity = performance.now();
        if (controller) controller.scrolled();
        return;
      }
      if (showing() && scrollGesture(e)) {
        lastActivity = performance.now();
        return;
      }
      if (e.type === 'pointermove') {
        // Browsers synthesize moves when content shifts under a still cursor.
        const { screenX: x, screenY: y } = e as PointerEvent;
        if (x === screenX && y === screenY) return;
        screenX = x;
        screenY = y;
      }
      touch();
    };

    const interrupt = () => {
      lastActivity = performance.now();
      controller?.interrupt();
    };
    interruptRef.current = interrupt;
    // A hidden document cannot draw, so the takeover is dropped at once. Coming back to the tab is the visitor's
    // doing, like any other input.
    const onVisibility = () => {
      if (document.visibilityState === 'hidden') interrupt();
      else touch();
    };

    for (const type of ACTIVITY_EVENTS) {
      window.addEventListener(type, onActivity, LISTEN);
    }
    window.addEventListener('resize', interrupt);
    // Losing focus neither interrupts nor counts as input: the takeover also runs in a window the visitor has
    // clicked away from.
    window.addEventListener('pagehide', interrupt);
    document.addEventListener('visibilitychange', onVisibility);
    window.visualViewport?.addEventListener('resize', interrupt);
    schedule(IDLE_PREP_AT_MS);

    return () => {
      disposed = true;
      for (const type of ACTIVITY_EVENTS) window.removeEventListener(type, onActivity, LISTEN);
      window.removeEventListener('resize', interrupt);
      window.removeEventListener('pagehide', interrupt);
      document.removeEventListener('visibilitychange', onVisibility);
      window.visualViewport?.removeEventListener('resize', interrupt);
      if (timer !== null) window.clearTimeout(timer);
      controller?.dispose();
      interruptRef.current = () => {};
    };
  }, [allowed]);

  useEffect(() => {
    interruptRef.current();
  }, [pathname]);

  return null;
}
