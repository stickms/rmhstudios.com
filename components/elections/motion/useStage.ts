import { useGsapScope } from './useGsapScope';
import { MOTION_QUERY } from './prefers';

/**
 * The staged entrances every RMH Elections page shares, driven by data
 * attributes so pages stay declarative:
 *
 * - `data-el-draw` on an `<svg>`: its strokes draw in (dash offset) as it enters.
 * - `data-el-rise`: rises 28px into place as it enters.
 * - `data-el-unfurl`: a ribbon banner unrolls from its centre (clip-path, never a fade).
 * - `data-el-spin`: a rosette turns a half-turn into place.
 * - `data-el-drift="<px>"`: ornament parallax, scrubbed against the page.
 *
 * Server HTML and reduced motion get the finished page: start states are set
 * only here, client-side, inside `MOTION_QUERY`, and the context reverts them
 * on unmount. `deps` re-run the setup (e.g. once live data has rendered).
 */
export function useStage<T extends HTMLElement = HTMLElement>(deps: unknown[] = []) {
  const ref = useGsapScope<T>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    const mm = gsap.matchMedia();
    mm.add(MOTION_QUERY, () => {
      const enter = (el: Element) => ({ trigger: el, start: 'top 90%', once: true });

      root.querySelectorAll<SVGSVGElement>('svg[data-el-draw]').forEach((svg) => {
        const strokes = Array.from(svg.querySelectorAll<SVGGeometryElement>('path, circle, line, polyline, ellipse'));
        const lengths = strokes.map((s) => {
          try {
            return Math.max(1, s.getTotalLength());
          } catch {
            return 400;
          }
        });
        strokes.forEach((s, i) => gsap.set(s, { strokeDasharray: lengths[i], strokeDashoffset: lengths[i] }));
        gsap.to(strokes, {
          strokeDashoffset: 0,
          duration: 1.6,
          ease: 'power2.out',
          stagger: 0.04,
          scrollTrigger: enter(svg),
          onComplete: () => gsap.set(strokes, { clearProps: 'strokeDasharray,strokeDashoffset' }),
        });
      });

      root.querySelectorAll<HTMLElement>('[data-el-rise]').forEach((el) => {
        gsap.from(el, { y: 28, autoAlpha: 0, duration: 0.9, ease: 'power3.out', scrollTrigger: enter(el) });
      });

      root.querySelectorAll<HTMLElement>('[data-el-unfurl]').forEach((el) => {
        gsap.fromTo(
          el,
          { clipPath: 'inset(0 50% 0 50%)' },
          {
            clipPath: 'inset(0 0% 0 0%)',
            duration: 1.1,
            ease: 'expo.out',
            scrollTrigger: enter(el),
            onComplete: () => gsap.set(el, { clearProps: 'clipPath' }),
          },
        );
      });

      root.querySelectorAll<HTMLElement | SVGElement>('[data-el-spin]').forEach((el) => {
        gsap.from(el, {
          rotation: -180,
          scale: 0.4,
          autoAlpha: 0,
          transformOrigin: '50% 50%',
          duration: 1.4,
          ease: 'back.out(1.6)',
          scrollTrigger: enter(el),
        });
      });

      root.querySelectorAll<HTMLElement | SVGElement>('[data-el-drift]').forEach((el) => {
        const px = Number(el.getAttribute('data-el-drift')) || 40;
        gsap.fromTo(
          el,
          { y: -px / 2 },
          {
            y: px / 2,
            ease: 'none',
            scrollTrigger: { trigger: el, start: 'top bottom', end: 'bottom top', scrub: true },
          },
        );
      });
    });
    return () => mm.revert();
  }, deps);
  return ref;
}
