import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';

/**
 * Every page of the microsite renders inside one of these. It owns the two pieces of motion every page shares,
 * so no page wires them by hand:
 *
 * - **Ornament draw-in.** Each `svg.orn` (rocailles, cartouches, bows, rosettes, frames) traces its `.orn-stroke`
 *   paths with a stroke-dash animation when it nears the viewport, then lets its `.orn-fill` gilding bloom in.
 * - **Staged reveals.** Each `[data-rise]` element rises 28px and fades in once on enter; a `[data-rise="stagger"]`
 *   parent rises its direct children one after another.
 *
 * The server HTML is the finished page: everything drawn, everything visible. Under reduced motion nothing is
 * touched. The start states are set in a layout effect, before the first painted frame after hydration.
 */
export function FashionPage({ children, className = '' }: { children: ReactNode; className?: string }) {
  const ref = useGsapScope<HTMLDivElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;

    for (const svg of Array.from(root.querySelectorAll<SVGSVGElement>('svg.orn'))) {
      // A pinned scene animates its own ornaments.
      if (svg.closest('[data-own-motion]')) continue;
      const strokes = Array.from(svg.querySelectorAll<SVGGeometryElement>('.orn-stroke')).filter(
        (el) => typeof el.getTotalLength === 'function',
      );
      const fills = svg.querySelectorAll('.orn-fill');
      for (const el of strokes) {
        const len = Math.ceil(el.getTotalLength());
        gsap.set(el, { strokeDasharray: len, strokeDashoffset: len });
      }
      if (fills.length) gsap.set(fills, { opacity: 0, scale: 0.7, transformOrigin: '50% 50%', transformBox: 'fill-box' });
      const tl = gsap.timeline({ scrollTrigger: { trigger: svg, start: 'top 92%', once: true } });
      if (strokes.length) tl.to(strokes, { strokeDashoffset: 0, duration: 1.5, ease: 'power2.inOut', stagger: 0.035 });
      if (fills.length) {
        tl.to(fills, { opacity: 1, scale: 1, duration: 0.7, ease: 'back.out(1.7)', stagger: 0.04 }, strokes.length ? '-=0.9' : 0);
      }
    }

    for (const el of Array.from(root.querySelectorAll<HTMLElement>('[data-rise]'))) {
      if (el.closest('[data-own-motion]')) continue;
      const targets = el.dataset.rise === 'stagger' ? Array.from(el.children) : [el];
      gsap.from(targets, {
        y: 28,
        opacity: 0,
        duration: 0.9,
        ease: 'power3.out',
        stagger: 0.09,
        scrollTrigger: { trigger: el, start: 'top 90%', once: true },
      });
    }
  });

  return (
    <div ref={ref} className={`fpage ${className}`.trim()}>
      {children}
    </div>
  );
}
