import { useEffect, useState } from 'react';
import { motionStill } from '@/lib/appearance/prefs';

function query(q: string): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia(q).matches;
}

/** True under the site's Still motion setting. Always false on the server. */
export function prefersReducedMotion(): boolean {
  return motionStill();
}

/** True for a mouse-like primary pointer (hover and precision). False on the server. */
export function hasFinePointer(): boolean {
  return query('(pointer: fine)');
}

/** True when the computed direction at `el` is right-to-left. */
export function isRtl(el: Element | null): boolean {
  if (!el || typeof getComputedStyle !== 'function') return false;
  return getComputedStyle(el).direction === 'rtl';
}

/**
 * The Still setting as React state: `null` on the server and on the first client render (so markup always matches),
 * then the live answer, updated if the visitor changes the setting.
 */
export function useReducedMotion(): boolean | null {
  const [reduced, setReduced] = useState<boolean | null>(null);
  useEffect(() => {
    const update = () => setReduced(motionStill());
    update();
    const mo = new MutationObserver(update);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
    return () => mo.disconnect();
  }, []);
  return reduced;
}
