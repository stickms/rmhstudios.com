/** Whether the reader wants nothing to move: the site's own "still" choice (WCAG 2.2.2). */
import { motionStill } from '@/lib/appearance/prefs';

export function prefersReducedMotion(): boolean {
  return motionStill();
}

/** True when entrance and ambient motion should be skipped and the final state drawn at once. */
export function calm(): boolean {
  return motionStill();
}
