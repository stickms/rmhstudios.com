/**
 * The one frame loop of the maximalist Rebar & Rutabaga pages (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md).
 *
 * The pages move all the time, so this is an IDLE-WHEN-UNSEEN loop (lib/__tests__/raf-loop-allowlist.test.ts): it runs
 * only while the motion setting is not Still, the tab is visible, and the element it animates is on screen. Toggling
 * Still while the page is open stops it at once (a MutationObserver on `<html data-jelly-motion>`), and the callback
 * is told so it can put its element back to the still pose. Pages call this and never `requestAnimationFrame`
 * themselves, so the allowlist holds one file for all of them.
 *
 * A loop wakes only as often as it draws. Any frame the main thread works in, the browser restyles every running
 * animation on the page, the compositor's included (measured in Chromium 158: 50 composited loops, 6000 restyles in
 * 2 s with one idle requestAnimationFrame beside them, none without it). So a boil drawn 12 times a second asks for
 * 12 frames, not 60 (`fps`), and a loop that answers the scroll (`scroll`) runs every frame only while the page
 * scrolls or while its tick says it is still settling (by returning `true`), then sleeps.
 *
 * It also reports the motion tier the page should build for:
 *   - `still`: the Still setting (or the server): nothing moves, nothing is hidden.
 *   - `lite`: a weak device or Data Saver (lib/low-end.ts): the still composition plus cheap compositor-only drifts;
 *     the loop runs at most 20 times a second.
 *   - `full`: everything.
 */
import { useEffect, useRef, useState, type RefObject } from 'react';
import { isLowEndCapability } from '@/lib/low-end';
import { motionStill } from '@/lib/appearance/prefs';

export type MotionTier = 'still' | 'lite' | 'full';

const readTier = (): MotionTier => (motionStill() ? 'still' : isLowEndCapability() ? 'lite' : 'full');

/** The motion tier, kept current while the page is open. `still` on the server and on the first client render. */
export function useMotionTier(): MotionTier {
  const [tier, setTier] = useState<MotionTier>('still');
  useEffect(() => {
    setTier(readTier());
    const mo = new MutationObserver(() => setTier(readTier()));
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
    return () => mo.disconnect();
  }, []);
  return tier;
}

export interface LoopOptions {
  /** Called once when the loop stops for Still, so the element can return to its still pose. */
  onStill?: () => void;
  /** Root margin for the on-screen test (default '120px'). */
  margin?: string;
  /**
   * How many times a second the loop needs to draw at rest. Leave it out for a loop that moves something every frame;
   * with `scroll` and no `fps`, the loop sleeps at rest.
   */
  fps?: number;
  /** Run every frame while the page scrolls (and while the tick returns `true`), as for a scroll-speed effect. */
  scroll?: boolean;
  /** Filled with a function that wakes the loop for the next frame, for motion a click starts. */
  wake?: { current: (() => void) | null };
}

/**
 * Run `tick(seconds, dt)` every frame while `ref`'s element can be seen and motion is allowed. `seconds` is a clock
 * that only advances while the loop runs, so motion resumes where it paused. Returns the current tier.
 */
export function useLiveLoop(
  ref: RefObject<Element | null>,
  tick: (seconds: number, dt: number) => boolean | void,
  opts: LoopOptions = {},
): MotionTier {
  const tier = useMotionTier();
  const tickRef = useRef(tick);
  tickRef.current = tick;
  const stillRef = useRef(opts.onStill);
  stillRef.current = opts.onStill;
  const clock = useRef(0);

  useEffect(() => {
    const el = ref.current;
    if (!el || tier === 'still') {
      stillRef.current?.();
      return;
    }
    let raf = 0;
    let timer = 0;
    let last = 0;
    let onScreen = false;
    let settling = false;
    let scrollUntil = 0;
    const minGap = tier === 'lite' ? 1 / 20 : 0;
    const restGap = opts.fps ? Math.max(minGap, 1 / opts.fps) : minGap;
    const everyFrame = !opts.fps && !opts.scroll;
    const frame = (now: number) => {
      raf = 0;
      const s = now / 1000;
      // a long sleep counts as a tenth of a second, so a spring or a boil never jumps
      const dt = last ? Math.min(0.1, s - last) : 0;
      if (dt === 0 || dt >= minGap) {
        last = s;
        clock.current += dt;
        settling = tickRef.current(clock.current, dt) === true;
      }
      schedule();
    };
    const schedule = () => {
      if (raf || timer || !onScreen || document.hidden) return;
      const hot = everyFrame || settling || performance.now() < scrollUntil;
      if (hot) {
        raf = requestAnimationFrame(frame);
        return;
      }
      // At rest the loop sleeps until its next drawing is due; the clock carries on from where it was.
      if (!opts.fps) return;
      timer = window.setTimeout(
        () => {
          timer = 0;
          if (!raf && onScreen && !document.hidden) raf = requestAnimationFrame(frame);
        },
        Math.max(0, restGap * 1000 - 4),
      );
    };
    const stop = () => {
      if (raf) cancelAnimationFrame(raf);
      window.clearTimeout(timer);
      raf = 0;
      timer = 0;
      last = 0;
    };
    const onScroll = () => {
      scrollUntil = performance.now() + 160;
      if (timer) {
        window.clearTimeout(timer);
        timer = 0;
      }
      schedule();
    };
    if (opts.scroll) window.addEventListener('scroll', onScroll, { passive: true });
    const wakeRef = opts.wake;
    if (wakeRef)
      wakeRef.current = () => {
        settling = true;
        if (timer) {
          window.clearTimeout(timer);
          timer = 0;
        }
        schedule();
      };
    const io = new IntersectionObserver(
      (entries) => {
        onScreen = entries.some((e) => e.isIntersecting);
        if (onScreen) {
          // one tick on arrival, so the element is drawn for where the page is now
          settling = true;
          schedule();
        } else stop();
      },
      { rootMargin: opts.margin ?? '120px' },
    );
    io.observe(el);
    const onVis = () => (document.hidden ? stop() : schedule());
    document.addEventListener('visibilitychange', onVis);
    return () => {
      stop();
      io.disconnect();
      if (opts.scroll) window.removeEventListener('scroll', onScroll);
      if (wakeRef) wakeRef.current = null;
      document.removeEventListener('visibilitychange', onVis);
    };
  }, [ref, tier, opts.margin, opts.fps, opts.scroll, opts.wake]);

  return tier;
}
