import { useCallback, useEffect, useRef, useState } from 'react';

/** How far a wheel or a finger travels to turn one folder, in CSS pixels, and the least time between two turns. */
const WHEEL_STEP = 80;
const SWIPE_STEP = 64;
const TURN_MS = 85;
/**
 * How long a folder must stay in front before it opens. The one falling in front of it hides it for longer than this
 * (200ms), so opening is never seen to wait, and a folder on the way to another never opens at all.
 */
const OPEN_MS = 160;
/** A pause this long ends a wheel gesture, so the next one starts from nothing. */
const WHEEL_REST_MS = 180;

const KEYS: Record<string, number> = { ArrowDown: 1, PageDown: 1, ArrowUp: -1, PageUp: -1 };

/**
 * Which folders are shut once the drawer sets out from one folder to another. Everything on the way is, and so is a
 * folder further on until it has stayed in front. One that comes back up was open when it went, and comes back open. Only
 * folders out of sight change, so none is seen to.
 */
export function shutOnTheWay(was: ReadonlySet<number>, from: number, to: number): ReadonlySet<number> {
  const next = new Set(was);
  for (let k = Math.min(from, to) + 1; k < Math.max(from, to); k++) next.add(k);
  if (to > from) next.add(to);
  else if (to < from) next.delete(to);
  return next;
}

/** True where the stylesheet has stacked the folders (ventures.css "THE DRAWER"); false for the plain list. */
const isDrawer = (el: HTMLElement | null): el is HTMLElement => !!el && getComputedStyle(el).position === 'relative';

/**
 * Which folder of the drawer is in front, and everything that turns it: the wheel, a swipe, the arrow keys, a tab, the
 * row of small folders, and `#id` in the address.
 *
 * The page does not scroll to do this. The drawer fits the window whole, so a wheel or a swipe over it turns folders
 * until the last one and then goes back to being the page's. That is also what makes it smooth: scrolling a page past a
 * pinned stage this size cost Firefox a full repaint a frame (70ms, REFERENCES.md); turning a folder in place moves one
 * layer. A longer trip turns the folders between one after another, 85ms apart, so it is seen to riffle, and those stay
 * shut (`shut`): seven open folders falling at once took Firefox 134ms a frame.
 *
 * The address keeps the folder in front (replaced, never pushed), so Back from a venture returns to its folder.
 */
export function useDrawer(stage: React.RefObject<HTMLElement | null>, ids: readonly string[]) {
  const [at, setAt] = useState(0);
  // Empty until the first turn, so the page before script, and the plain list, is every folder open.
  const [shut, setShut] = useState<ReadonlySet<number>>(new Set());
  const now = useRef(0);
  const goal = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const opening = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const last = ids.length - 1;

  const turn = useCallback(function turn() {
    const d = Math.sign(goal.current - now.current);
    if (!d) {
      timer.current = undefined;
      return;
    }
    now.current += d;
    setAt(now.current);
    clearTimeout(opening.current);
    opening.current = setTimeout(() => {
      setShut((was) => new Set([...was].filter((i) => i !== now.current)));
    }, OPEN_MS);
    timer.current = setTimeout(turn, TURN_MS);
  }, []);

  /** Riffle to folder `i`. False when it is already where the drawer is going, or the drawer is a plain list. */
  const go = useCallback(
    (i: number): boolean => {
      const to = Math.min(last, Math.max(0, i));
      if (!isDrawer(stage.current)) return false;
      // A trip cut short (its timer cleared by a remount) resumes; one under way to the same place carries on.
      if (to === goal.current && (timer.current !== undefined || to === now.current)) return false;
      goal.current = to;
      const from = now.current;
      setShut((was) => shutOnTheWay(was, from, to));
      if (timer.current === undefined) turn();
      return true;
    },
    [last, stage, turn],
  );

  // The address: read on arrival and on a hash typed or followed later, written when the drawer comes to rest.
  useEffect(() => {
    const read = () => {
      const i = ids.indexOf(decodeURIComponent(window.location.hash.slice(1)));
      if (i >= 0) go(i);
    };
    read();
    window.addEventListener('hashchange', read);
    return () => window.removeEventListener('hashchange', read);
  }, [go, ids]);
  useEffect(() => {
    const id = setTimeout(() => {
      if (!isDrawer(stage.current)) return;
      const hash = at ? `#${ids[at]}` : '';
      if (window.location.hash === hash) return;
      // The prototype's own method: the router wraps the instance's, and a folder turning is not a navigation.
      History.prototype.replaceState.call(
        window.history,
        window.history.state,
        '',
        window.location.pathname + window.location.search + hash,
      );
    }, 400);
    return () => clearTimeout(id);
  }, [at, ids, stage]);

  useEffect(() => {
    const el = stage.current!;
    let sum = 0;
    let lastWheel = 0;
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey || Math.abs(e.deltaX) > Math.abs(e.deltaY) || !isDrawer(el)) return;
      if (e.timeStamp - lastWheel > WHEEL_REST_MS || Math.sign(e.deltaY) !== Math.sign(sum)) sum = 0;
      const fresh = e.timeStamp - lastWheel > WHEEL_REST_MS;
      lastWheel = e.timeStamp;
      const dir = Math.sign(e.deltaY);
      const room = dir > 0 ? goal.current < last : goal.current > 0;
      // At either end a new gesture is the page's; the tail of one that turned folders is still the drawer's.
      if (!room) {
        if (!fresh) e.preventDefault();
        else lastWheel = 0;
        return;
      }
      e.preventDefault();
      sum += e.deltaMode === WheelEvent.DOM_DELTA_LINE ? e.deltaY * 32 : e.deltaY;
      const n = Math.trunc(sum / WHEEL_STEP);
      if (!n) return;
      // One notch of a wheel is one folder, however large the notch; a long flick is as many as it covers.
      sum = 0;
      go(goal.current + Math.max(-2, Math.min(2, n)));
    };

    let y0: number | null = null;
    let x0 = 0;
    let owned = false;
    const onStart = (e: TouchEvent) => {
      const t = e.touches[0]!;
      y0 = e.touches.length === 1 ? t.clientY : null;
      x0 = t.clientX;
      owned = false;
    };
    const onMove = (e: TouchEvent) => {
      if (y0 === null || !isDrawer(el)) return;
      const t = e.touches[0]!;
      const dy = y0 - t.clientY;
      if (!owned) {
        if (Math.abs(dy) < 6 || Math.abs(t.clientX - x0) > Math.abs(dy)) return;
        // A swipe with nowhere to turn is the page's (and the browser's pull to refresh).
        if (dy > 0 ? goal.current >= last : goal.current <= 0) {
          y0 = null;
          return;
        }
        owned = true;
      }
      if (e.cancelable) e.preventDefault();
      if (Math.abs(dy) < SWIPE_STEP) return;
      go(goal.current + Math.sign(dy));
      y0 = t.clientY;
    };

    const onKey = (e: KeyboardEvent) => {
      if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || e.defaultPrevented) return;
      const from = e.target as HTMLElement;
      if (from !== document.body && !el.contains(from)) return;
      const rtl = getComputedStyle(el).direction === 'rtl';
      const side = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
      const step = KEYS[e.key] ?? (rtl ? -side : side);
      const to = e.key === 'Home' ? 0 : e.key === 'End' ? last : step ? goal.current + step : null;
      if (to === null || !go(to)) return;
      e.preventDefault();
      // The focus goes with the drawer, so Enter opens the folder in front.
      const kind = from.closest('.hv-lip') ? '.hv-mini' : el.contains(from) ? '.hv-open' : null;
      if (kind) el.querySelectorAll<HTMLElement>(kind)[goal.current]?.focus({ preventScroll: true });
    };

    el.addEventListener('wheel', onWheel, { passive: false });
    el.addEventListener('touchstart', onStart, { passive: true });
    el.addEventListener('touchmove', onMove, { passive: false });
    window.addEventListener('keydown', onKey);
    return () => {
      clearTimeout(timer.current);
      timer.current = undefined;
      el.removeEventListener('wheel', onWheel);
      el.removeEventListener('touchstart', onStart);
      el.removeEventListener('touchmove', onMove);
      window.removeEventListener('keydown', onKey);
    };
  }, [go, last, stage]);

  return { at, shut, go };
}
