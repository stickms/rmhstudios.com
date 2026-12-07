import { useGsapScope } from './useGsapScope';

/**
 * The motion every RMH Deeplink page shares, scoped to the element the returned ref is put on:
 *
 *  - `[data-draw]` strokes (the ornament: frames, filigree, astrolabe rings) draw themselves in as they enter, like an
 *    engraver's burin; ornament only, never text.
 *  - `.dl-rise` blocks rise 28px and fade in once, staggered within their parent.
 *  - `.dl-trace` figure paths (oscilloscope traces, decoded velocities) draw along with the scroll while their figure
 *    crosses the viewport (scrubbed), so a reader can run a trace back and forth.
 *
 * Server HTML has none of these start states: everything is drawn and visible until the client arms it, and under
 * reduced motion it is never armed.
 */
export function usePageMotion<T extends HTMLElement = HTMLElement>(deps: unknown[] = []) {
  return useGsapScope<T>(({ gsap, reduced }) => {
    if (reduced) return;

    gsap.utils.toArray<SVGGeometryElement>('[data-draw]').forEach((el) => {
      const len = typeof el.getTotalLength === 'function' ? el.getTotalLength() : 0;
      if (!len) return;
      gsap.fromTo(
        el,
        { strokeDasharray: len, strokeDashoffset: len },
        {
          strokeDashoffset: 0,
          duration: 1.6,
          ease: 'power2.inOut',
          scrollTrigger: { trigger: el, start: 'top 92%', once: true },
          onComplete: () => {
            el.style.strokeDasharray = '';
            el.style.strokeDashoffset = '';
          },
        },
      );
    });

    gsap.utils.toArray<HTMLElement>('.dl-rise').forEach((el) => {
      gsap.from(el, {
        y: 28,
        autoAlpha: 0,
        duration: 0.9,
        ease: 'power3.out',
        scrollTrigger: { trigger: el, start: 'top 88%', once: true },
      });
    });

    gsap.utils.toArray<SVGGeometryElement>('.dl-trace').forEach((el) => {
      const len = typeof el.getTotalLength === 'function' ? el.getTotalLength() : 0;
      if (!len) return;
      const fig = el.closest('figure') ?? el;
      gsap.fromTo(
        el,
        { strokeDasharray: len, strokeDashoffset: len },
        {
          strokeDashoffset: 0,
          ease: 'none',
          scrollTrigger: { trigger: fig, start: 'top 85%', end: 'center 45%', scrub: 0.6 },
        },
      );
    });
  }, deps);
}
