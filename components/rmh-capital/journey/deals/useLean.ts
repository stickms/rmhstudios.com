/**
 * The tape's speed as a number the CSS can read: `useLean(ref)` writes `--rc-lean` on the element in `ref`, from -1 to 1
 * (three decimals), while the tape is moving. Positive means the tape travels forward, toward the inline end, in both
 * writing directions. The Deals chapter swings each ticket's slip about its staff with it, like a flag in the wind.
 *
 * The value follows the speed on a spring, so it overshoots a little and settles to 0 when the tape stops; the
 * property is then removed, so at rest nothing is transformed and text stays sharp. Frames come from `gsap.ticker`.
 * The ticker callback is added on the scroller's first `scroll` event and removed once the value and its speed are
 * under 0.001 and no scroll has come for 120ms. It runs only for a fine pointer and only while the element is on
 * screen.
 */
import { useEffect } from 'react';
import type { RefObject } from 'react';
import { gsap } from '../../tape/gsap';

/** The tape's speed, in screens per second, that leans the slips all the way. */
export const LEAN_FULL_SPEED = 1.2;
const STIFFNESS = 170;
const DAMPING = 18;
const MASS = 1;
const MAX_DT_MS = 32;
const SETTLED = 0.001;
const QUIET_MS = 120;
/** The most the spring may reach while it overshoots. */
const LEAN_LIMIT = 1.2;

export interface LeanState {
  /** The value written to `--rc-lean`. */
  x: number;
  /** Its rate of change, per second. */
  v: number;
}

/** The target for a tape speed: `delta` px forward over `dtMs`, on a screen `width` px wide. */
export function leanTarget(delta: number, width: number, dtMs: number): number {
  if (!(width > 0) || !(dtMs > 0)) return 0;
  const screensPerSecond = delta / width / (dtMs / 1000);
  return Math.max(-1, Math.min(1, screensPerSecond / LEAN_FULL_SPEED));
}

/** One step of the spring toward `target` (semi-implicit Euler, dt capped at 32ms). */
export function stepLean(state: LeanState, target: number, dtMs: number): LeanState {
  const dt = Math.max(0, Math.min(dtMs, MAX_DT_MS)) / 1000;
  const a = (STIFFNESS * (target - state.x) - DAMPING * state.v) / MASS;
  const v = state.v + a * dt;
  const x = Math.max(-LEAN_LIMIT, Math.min(LEAN_LIMIT, state.x + v * dt));
  return { x, v: x === LEAN_LIMIT || x === -LEAN_LIMIT ? 0 : v };
}

export function useLean(ref: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof window === 'undefined') return;
    if (typeof window.matchMedia !== 'function' || !window.matchMedia('(pointer: fine)').matches) return;
    const scroller = el.closest<HTMLElement>('[data-rc-scroller]');
    if (!scroller) return;

    let visible = typeof IntersectionObserver !== 'function';
    let running = false;
    let state: LeanState = { x: 0, v: 0 };
    let lastLeft = scroller.scrollLeft;
    let lastScroll = 0;
    let sign = 1;

    const stop = () => {
      if (running) gsap.ticker.remove(tick);
      running = false;
      state = { x: 0, v: 0 };
      el.style.removeProperty('--rc-lean');
      lastLeft = scroller.scrollLeft;
    };

    function tick(_time: number, deltaTime: number) {
      const left = scroller!.scrollLeft;
      const delta = (left - lastLeft) * sign;
      lastLeft = left;
      const dt = Math.min(deltaTime, MAX_DT_MS);
      state = stepLean(state, leanTarget(delta, scroller!.clientWidth, deltaTime), dt);
      const quiet = performance.now() - lastScroll > QUIET_MS;
      if (quiet && Math.abs(state.x) < SETTLED && Math.abs(state.v) < SETTLED) {
        stop();
        return;
      }
      el!.style.setProperty('--rc-lean', (Math.round(state.x * 1000) / 1000).toFixed(3));
    }

    const onScroll = () => {
      lastScroll = performance.now();
      if (!visible) {
        lastLeft = scroller.scrollLeft;
        return;
      }
      if (running) return;
      sign = getComputedStyle(scroller).direction === 'rtl' ? -1 : 1;
      running = true;
      gsap.ticker.add(tick);
    };

    const io =
      typeof IntersectionObserver === 'function'
        ? new IntersectionObserver((entries) => {
            for (const en of entries) visible = en.isIntersecting;
            if (!visible) stop();
          })
        : null;
    io?.observe(el);
    scroller.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      scroller.removeEventListener('scroll', onScroll);
      io?.disconnect();
      stop();
    };
  }, [ref]);
}
