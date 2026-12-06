import { useEffect, useState } from 'react';

const REDUCED = '(prefers-reduced-motion: reduce)';

function query(q: string): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia(q).matches;
}

/** True when the visitor asked for reduced motion. Always false on the server. */
export function prefersReducedMotion(): boolean {
  return query(REDUCED);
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
 * Reduced motion as React state: `null` on the server and on the first client render (so markup always matches),
 * then the live answer, updated if the visitor changes the setting.
 */
export function useReducedMotion(): boolean | null {
  const [reduced, setReduced] = useState<boolean | null>(null);
  useEffect(() => {
    if (typeof window.matchMedia !== 'function') {
      setReduced(false);
      return;
    }
    const mq = window.matchMedia(REDUCED);
    const update = () => setReduced(mq.matches);
    update();
    mq.addEventListener('change', update);
    return () => mq.removeEventListener('change', update);
  }, []);
  return reduced;
}
