import { formatNumber } from '@/lib/core/format';
import { useGsapScope } from './useGsapScope';

/**
 * The page-wide motion pass, declared in markup so pages stay plain JSX:
 *
 * - `[data-rise]`     rises 28px out of the dark once it scrolls in.
 * - `[data-stagger]`  its direct children rise one after another.
 * - `[data-draw]`     an ornament: its `.k-draw` strokes are drawn in, stroke by stroke.
 * - `[data-count]`    a number ticks up to the value already in its text.
 * - `[data-drift]`    an ornament drifts against the scroll by the given factor (scrubbed parallax).
 *
 * Server HTML is the finished page: everything visible, every stroke drawn, every number final.
 * Anything already on screen when the pass arms is left alone, so hydration never hides what the
 * reader is looking at (the first screen's own entrance is CSS, which runs from first paint).
 * Under reduced motion nothing is armed at all.
 */
export function usePageMotion<T extends HTMLElement = HTMLElement>(deps: unknown[] = []) {
  return useGsapScope<T>(({ gsap, ScrollTrigger, reduced }) => {
    if (reduced) return;
    const inView = (el: Element) => ScrollTrigger.isInViewport(el, 0.02);
    const restores: (() => void)[] = [];

    gsap.utils.toArray<HTMLElement>('[data-rise]').forEach((el) => {
      if (inView(el)) return;
      gsap.from(el, {
        y: 28,
        autoAlpha: 0,
        duration: 1.1,
        ease: 'expo.out',
        scrollTrigger: { trigger: el, start: 'top 88%', once: true },
      });
    });

    gsap.utils.toArray<HTMLElement>('[data-stagger]').forEach((el) => {
      if (inView(el)) return;
      gsap.from(el.children, {
        y: 34,
        autoAlpha: 0,
        duration: 1,
        ease: 'expo.out',
        stagger: 0.09,
        scrollTrigger: { trigger: el, start: 'top 85%', once: true },
      });
    });

    gsap.utils.toArray<SVGSVGElement>('[data-draw]').forEach((svg) => {
      if (inView(svg)) return;
      const strokes = svg.querySelectorAll<SVGPathElement>('.k-draw');
      if (!strokes.length) return;
      gsap.set(strokes, { strokeDasharray: 1, strokeDashoffset: 1 });
      gsap.to(strokes, {
        strokeDashoffset: 0,
        duration: 2.2,
        ease: 'power2.inOut',
        stagger: { each: 0.12, from: 'center' },
        scrollTrigger: { trigger: svg, start: 'top 90%', once: true },
        onComplete: () => gsap.set(strokes, { clearProps: 'strokeDasharray,strokeDashoffset' }),
      });
    });

    gsap.utils.toArray<HTMLElement>('[data-count]').forEach((el) => {
      if (inView(el)) return;
      const final = el.textContent ?? '';
      const match = /[\d.,]+/.exec(final);
      if (!match) return;
      const target = Number(match[0].replace(/,/g, ''));
      if (!Number.isFinite(target)) return;
      const decimals = (match[0].split('.')[1] ?? '').length;
      const counter = { v: 0 };
      const paint = () => {
        const n = formatNumber(counter.v, 'en', {
          minimumFractionDigits: decimals,
          maximumFractionDigits: decimals,
        });
        el.textContent = final.replace(match[0], n);
      };
      paint();
      gsap.to(counter, {
        v: target,
        duration: 1.6,
        ease: 'power3.out',
        onUpdate: paint,
        onComplete: () => {
          el.textContent = final;
        },
        scrollTrigger: { trigger: el, start: 'top 90%', once: true },
      });
      restores.push(() => {
        el.textContent = final;
      });
    });

    gsap.utils.toArray<HTMLElement>('[data-drift]').forEach((el) => {
      const k = Number(el.dataset.drift) || 0.15;
      gsap.fromTo(
        el,
        { yPercent: -k * 50 },
        {
          yPercent: k * 50,
          ease: 'none',
          scrollTrigger: { trigger: el.parentElement ?? el, start: 'top bottom', end: 'bottom top', scrub: true },
        },
      );
    });

    return () => restores.forEach((restore) => restore());
  }, deps);
}
