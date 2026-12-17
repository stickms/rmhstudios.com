/**
 * The one frame loop of the maximalist Rebar & Rutabaga pages (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md).
 *
 * The pages move all the time, so this is an IDLE-WHEN-UNSEEN loop (lib/__tests__/raf-loop-allowlist.test.ts): it runs
 * only while the motion setting is not Still, the tab is visible, and the element it animates is on screen. Toggling
 * Still while the page is open stops it at once (a MutationObserver on `<html data-jelly-motion>`), and the callback
 * is told so it can put its element back to the still pose. Pages call this and never `requestAnimationFrame`
 * themselves, so the allowlist holds one file for all of them.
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
}

/**
 * Run `tick(seconds, dt)` every frame while `ref`'s element can be seen and motion is allowed. `seconds` is a clock
 * that only advances while the loop runs, so motion resumes where it paused. Returns the current tier.
 */
export function useLiveLoop(ref: RefObject<Element | null>, tick: (seconds: number, dt: number) => void, opts: LoopOptions = {}): MotionTier {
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
    let last = 0;
    let onScreen = false;
    const minGap = tier === 'lite' ? 1 / 20 : 0;
    const frame = (now: number) => {
      raf = 0;
      const s = now / 1000;
      const dt = last ? Math.min(0.1, s - last) : 0;
      if (dt === 0 || dt >= minGap) {
        last = s;
        clock.current += dt;
        tickRef.current(clock.current, dt);
      }
      schedule();
    };
    const schedule = () => {
      if (!raf && onScreen && !document.hidden) raf = requestAnimationFrame(frame);
    };
    const stop = () => {
      if (raf) cancelAnimationFrame(raf);
      raf = 0;
      last = 0;
    };
    const io = new IntersectionObserver(
      (entries) => {
        onScreen = entries.some((e) => e.isIntersecting);
        if (onScreen) schedule();
        else stop();
      },
      { rootMargin: opts.margin ?? '120px' },
    );
    io.observe(el);
    const onVis = () => (document.hidden ? stop() : schedule());
    document.addEventListener('visibilitychange', onVis);
    return () => {
      stop();
      io.disconnect();
      document.removeEventListener('visibilitychange', onVis);
    };
  }, [ref, tier, opts.margin]);

  return tier;
}
