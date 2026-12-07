import { useEffect, useLayoutEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { gsap, ScrollTrigger } from './gsap';
import { PIN_QUERY, prefersReducedMotion } from './prefers';

/** Layout effect in the browser (start states land before paint), plain effect on the server. */
const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export interface GsapScopeContext {
  gsap: typeof gsap;
  ScrollTrigger: typeof ScrollTrigger;
  reduced: boolean;
  /** The scope element itself. */
  root: HTMLElement;
}

/**
 * Runs `setup` inside a `gsap.context` scoped to the returned ref, client-side
 * only, and reverts it on unmount (and before a re-run). Reverting kills the
 * context's tweens and ScrollTriggers, so moving between pages never stacks a
 * pin. `setup` may return a cleanup for anything it made itself.
 */
export function useGsapScope<T extends HTMLElement = HTMLElement>(
  setup: (ctx: GsapScopeContext) => void | (() => void),
  deps: unknown[] = [],
): RefObject<T | null> {
  const ref = useRef<T>(null);
  useIsoLayoutEffect(() => {
    const root = ref.current;
    if (!root) return;
    const reduced = prefersReducedMotion();
    let cleanup: void | (() => void);
    const ctx = gsap.context(() => {
      cleanup = setup({ gsap, ScrollTrigger, reduced, root });
    }, root);
    return () => {
      cleanup?.();
      ctx.revert();
    };
  }, deps);
  return ref;
}

/**
 * A pinned, scrubbed scene: `build` receives a paused timeline and fills it; the
 * scene pins for `length` (a ScrollTrigger `end`, e.g. `+=140%`) and the
 * timeline follows the scrollbar. Only under `PIN_QUERY`: on a phone, a short
 * window or with reduced motion nothing is pinned and the scene stays as the
 * server drew it (its finished state).
 */
export function usePinnedScene<T extends HTMLElement = HTMLElement>(
  build: (tl: gsap.core.Timeline, root: HTMLElement) => void,
  length = '+=140%',
  deps: unknown[] = [],
): RefObject<T | null> {
  return useGsapScope<T>(({ gsap: g, root }) => {
    const mm = g.matchMedia();
    mm.add(PIN_QUERY, () => {
      const tl = g.timeline({
        defaults: { ease: 'none' },
        scrollTrigger: { trigger: root, start: 'top top', end: length, pin: true, scrub: 0.6, anticipatePin: 1 },
      });
      build(tl, root);
    });
    return () => mm.revert();
  }, deps);
}
