/**
 * The glide (M8, ./tab-glide.ts) for a tab-like strip that is not `<Tabs>`: a game's or an app's own strip that marks
 * its selected tab with a line. The strip renders `<GlideIndicator>` as its first child and calls `useTabGlide`; its
 * stylesheet hides the selected tab's own line while the strip carries `data-tab-gliding` and colours the indicator
 * with `--tab-glide-ink`. At rest, under Still and with no script the strip is exactly as it was: the selected tab
 * draws its own line.
 *
 * The strip must be the indicator's containing block (`position: relative`), and, if it scrolls, its own scroller, so
 * the indicator rides the scroll.
 */
import { useEffect, useLayoutEffect, useRef, type Ref, type RefObject } from 'react';
import { motionStill } from '@/lib/appearance/prefs';
import {
  canGlide,
  glide,
  holdAt,
  holdGlide,
  isGliding,
  measureTab,
  releaseGlide,
  retarget,
  stopGlide,
  type TabGeometry,
} from './tab-glide';

/** The strip's one travelling marker: hidden except while the selection changes. */
export function GlideIndicator({ ref }: { ref: Ref<HTMLSpanElement> }) {
  return (
    <span ref={ref} aria-hidden data-tab-indicator="">
      <span data-tab-indicator-slice="start" />
      <span data-tab-indicator-slice="mid" />
      <span data-tab-indicator-slice="end" />
    </span>
  );
}

/**
 * Glide `indicator` to the strip's selected tab (`activeSelector`, matched among the strip's descendants) whenever
 * `value` changes. Layout is read only in a ResizeObserver callback or the frame after the change, never in a mount
 * effect (components/ui/tabs.tsx, NAV-1).
 */
export function useTabGlide(
  stripRef: RefObject<HTMLElement | null>,
  indicatorRef: RefObject<HTMLElement | null>,
  value: string | number,
  activeSelector: string,
): void {
  const geoRef = useRef<TabGeometry | null>(null);
  const shownRef = useRef(value);
  const selectorRef = useRef(activeSelector);
  selectorRef.current = activeSelector;

  useEffect(() => {
    const strip = stripRef.current;
    if (!strip || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => {
      const ind = indicatorRef.current;
      const active = strip.querySelector<HTMLElement>(selectorRef.current);
      if (ind && active && !strip.hasAttribute('data-tab-gliding')) geoRef.current = measureTab(ind, active);
    });
    ro.observe(strip);
    return () => ro.disconnect();
  }, [stripRef, indicatorRef]);

  useLayoutEffect(() => {
    if (shownRef.current === value) return;
    shownRef.current = value;
    const strip = stripRef.current;
    const ind = indicatorRef.current;
    if (!strip || !ind) return;
    if (motionStill()) {
      stopGlide(strip, ind);
      return;
    }
    // A glide still running keeps moving through the commit and is retargeted once measured (never pinned, which
    // froze it); only when nothing runs is the indicator pinned where the marker was. Writes only, in the commit: the
    // new tab's line steps aside before any frame can show it.
    const running = isGliding(ind);
    const from = running ? null : geoRef.current;
    if (running) holdGlide(ind);
    else if (from) holdAt(strip, ind, from);
    else {
      stopGlide(strip, ind);
      return;
    }
    const raf = requestAnimationFrame(() => {
      const active = strip.querySelector<HTMLElement>(selectorRef.current);
      if (!active || !canGlide(ind)) {
        stopGlide(strip, ind);
        return;
      }
      const to = measureTab(ind, active);
      geoRef.current = to;
      if (running) {
        retarget(strip, ind, to);
        releaseGlide(strip, ind);
      } else if (!glide(strip, ind, from!, to)) stopGlide(strip, ind);
    });
    return () => cancelAnimationFrame(raf);
  }, [value, stripRef, indicatorRef]);
}
