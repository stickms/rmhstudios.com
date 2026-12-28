import { motionStill } from '@/lib/appearance/prefs';

/** Nothing here moves by itself under the Still setting or when the system asks for less motion. */
export function still(): boolean {
  return motionStill() || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}
