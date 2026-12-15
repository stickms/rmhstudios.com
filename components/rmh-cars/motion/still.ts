import { useEffect, useState } from 'react';
import { motionStill } from '@/lib/appearance/prefs';

/**
 * The Cars still path: the Globe motion setting Still (`html[data-jelly-motion='still']`). Under it, no door swings
 * and nothing scrubs.
 */
export function isStill(): boolean {
  if (typeof window === 'undefined') return true;
  return motionStill();
}

/**
 * `isStill()` as state, updated when the setting changes. It drives effects only, never markup, so
 * the client reads it on its first render (the server has no setting) and no effect starts motion it would then stop.
 */
export function useStill(): boolean {
  const [still, setStill] = useState(() => typeof window !== 'undefined' && isStill());
  useEffect(() => {
    const read = () => setStill(isStill());
    read();
    const obs = typeof MutationObserver === 'undefined' ? null : new MutationObserver(read);
    obs?.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
    return () => {
      obs?.disconnect();
    };
  }, []);
  return still;
}
