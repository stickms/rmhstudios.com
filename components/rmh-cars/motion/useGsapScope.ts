import { useEffect, useLayoutEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { gsap, ScrollTrigger } from './gsap';
import { prefersReducedMotion } from './prefers';

/**
 * Layout effect on the client, so a start state (an ornament's undrawn stroke, a
 * rise offset) applies before first paint and nothing flashes; a plain effect on
 * the server, where nothing runs anyway.
 */
const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export interface GsapScopeContext {
  gsap: typeof gsap;
  ScrollTrigger: typeof ScrollTrigger;
  reduced: boolean;
}

/**
 * Runs `setup` inside a `gsap.context` scoped to the returned ref, client-side
 * only, and reverts it on unmount (and before a re-run). Reverting kills the
 * context's tweens, ScrollTriggers and `matchMedia` branches, so navigating
 * Home -> Showroom -> Home never stacks a pin.
 */
export function useGsapScope<T extends HTMLElement = HTMLElement>(
  setup: (ctx: GsapScopeContext) => void | (() => void),
  deps: unknown[] = [],
): RefObject<T | null> {
  const ref = useRef<T>(null);
  useIsoLayoutEffect(() => {
    const reduced = prefersReducedMotion();
    const ctx = gsap.context(() => setup({ gsap, ScrollTrigger, reduced }), ref.current ?? undefined);
    return () => ctx.revert();
  }, deps);
  return ref;
}
