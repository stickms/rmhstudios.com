import { useEffect, useLayoutEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { gsap, ScrollTrigger } from './gsap';
import { prefersReducedMotion } from './prefers';

/** Layout effect on the client (start states apply before paint), plain effect on the server (where nothing runs). */
const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export interface GsapScopeContext {
  gsap: typeof gsap;
  ScrollTrigger: typeof ScrollTrigger;
  reduced: boolean;
}

/**
 * Runs `setup` inside a `gsap.context` scoped to the returned ref, client-side
 * only, and reverts it on unmount and before each re-run, so moving between the
 * microsite's pages never stacks a pin or leaves a ScrollTrigger behind. `setup`
 * may return a cleanup for anything it built itself.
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
