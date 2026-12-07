/** Whether the reader wants nothing to move: the OS setting or the site's own "still" choice (WCAG 2.2.2). */
import { motionStill } from '@/lib/appearance/prefs';

export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** True when entrance and ambient motion should be skipped and the final state drawn at once. */
export function calm(): boolean {
  return prefersReducedMotion() || motionStill();
}
