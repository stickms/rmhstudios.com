/**
 * useOnScreen: an `IntersectionObserver` boolean that follows an element in and out of the viewport.
 *
 * Unlike `hooks/useNearViewport`, which latches true the first time, this flips back to false when the element
 * leaves, so a looping element (the live dot, the caret, the working dots, the plotting pulse) can pause while nobody
 * can see it: its host gets `data-offscreen` and `styles/base.css` sets `animation-play-state: paused` there (spec
 * section 6.8). Defaults to true where there is no observer, so a loop is never stuck paused.
 */
import { useEffect, useState, type RefObject } from 'react';

export function useOnScreen<T extends Element>(ref: RefObject<T | null>, enabled = true): boolean {
  const [onScreen, setOnScreen] = useState(true);
  useEffect(() => {
    const el = ref.current;
    if (!enabled || !el || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver((entries) => {
      const last = entries[entries.length - 1];
      if (last) setOnScreen(last.isIntersecting);
    });
    io.observe(el);
    return () => io.disconnect();
  }, [ref, enabled]);
  return onScreen;
}
