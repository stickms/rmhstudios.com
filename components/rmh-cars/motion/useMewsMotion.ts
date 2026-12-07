import { useEffect, useLayoutEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { gsap, ScrollTrigger } from './gsap';
import { MOTION_QUERY } from './prefers';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

/**
 * The motion every Mews page shares, attached to the page's root:
 *
 *  - ornament draws in: every `svg` holding `[data-draw]` strokes draws them on
 *    when it enters (strokes carry `pathLength={1}`, so one dash rule fits all);
 *  - coach wheels roll: every `[data-spin]` inside `.rmhc-roll` turns with the
 *    page's scroll position, scrubbed, as if the page were the road;
 *  - coach lines grow out of their spring flourish;
 *  - `[data-rise]` blocks rise 28px and fade in once.
 *
 * Server HTML and reduced motion get none of it: every stroke drawn, every
 * block in place. A scene that drives its own strokes (`[data-draw-manual]`)
 * is left alone. Everything is reverted on unmount.
 */
export function useMewsMotion<T extends HTMLElement = HTMLDivElement>(deps: unknown[] = []): RefObject<T | null> {
  const ref = useRef<T>(null);
  useIsoLayoutEffect(() => {
    const root = ref.current;
    if (!root) return;
    const mm = gsap.matchMedia(root);
    mm.add(MOTION_QUERY, () => {
      const svgs = Array.from(root.querySelectorAll<SVGSVGElement>('svg')).filter(
        (svg) => svg.querySelector('[data-draw]') && !svg.closest('[data-draw-manual]'),
      );
      for (const svg of svgs) {
        gsap.fromTo(
          svg.querySelectorAll('[data-draw]'),
          { strokeDasharray: 1, strokeDashoffset: 1 },
          {
            strokeDashoffset: 0,
            duration: 1.8,
            ease: 'power2.inOut',
            stagger: 0.07,
            scrollTrigger: { trigger: svg, start: 'top 94%', once: true },
          },
        );
      }

      root.querySelectorAll<SVGGElement>('.rmhc-roll [data-spin]').forEach((wheel, i) => {
        gsap.to(wheel, {
          rotation: i % 2 ? -540 : 540,
          ease: 'none',
          transformOrigin: '50% 50%',
          scrollTrigger: { trigger: document.documentElement, start: 0, end: 'max', scrub: 0.8 },
        });
      });

      root.querySelectorAll<HTMLElement>('.rmhc-coachline').forEach((line) => {
        gsap.from(line.querySelectorAll('.rmhc-coachline-rule'), {
          scaleX: 0,
          duration: 1.2,
          ease: 'power3.out',
          scrollTrigger: { trigger: line, start: 'top 92%', once: true },
        });
      });

      const rise = root.querySelectorAll<HTMLElement>('[data-rise]');
      if (rise.length) {
        gsap.set(rise, { y: 28, opacity: 0 });
        ScrollTrigger.batch(rise, {
          start: 'top 92%',
          once: true,
          onEnter: (batch) => gsap.to(batch, { y: 0, opacity: 1, duration: 0.9, ease: 'power3.out', stagger: 0.08 }),
        });
      }
    });
    return () => mm.revert();
  }, deps);
  return ref;
}
