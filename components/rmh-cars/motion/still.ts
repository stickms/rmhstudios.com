import { useEffect, useState } from 'react';
import { motionStill } from '@/lib/appearance/prefs';

const REDUCE = '(prefers-reduced-motion: reduce)';

/**
 * The Cars still path: the Globe motion setting Still (`html[data-jelly-motion='still']`), and the OS reduced-motion
 * preference as well, which the coach-house keeps honouring. Under either, no door swings and nothing scrubs.
 */
export function isStill(): boolean {
  if (typeof window === 'undefined') return true;
  return motionStill() || window.matchMedia(REDUCE).matches;
}

/**
 * `isStill()` as state, updated when the setting or the preference changes. It drives effects only, never markup, so
 * the client reads it on its first render (the server has no setting) and no effect starts motion it would then stop.
 */
export function useStill(): boolean {
  const [still, setStill] = useState(() => typeof window !== 'undefined' && isStill());
  useEffect(() => {
    const read = () => setStill(isStill());
    read();
    const mq = window.matchMedia(REDUCE);
    mq.addEventListener('change', read);
    const obs = typeof MutationObserver === 'undefined' ? null : new MutationObserver(read);
    obs?.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
    return () => {
      mq.removeEventListener('change', read);
      obs?.disconnect();
    };
  }, []);
  return still;
}
