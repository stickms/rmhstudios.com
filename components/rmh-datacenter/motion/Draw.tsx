import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';

/**
 * Draws the ornament inside it: every descendant marked `data-draw` (an SVG shape carrying `pathLength="1"`) is
 * stroked in from nothing, then everything marked `data-gild` (fills, glass, gold leaf) warms in behind the lines.
 *
 * The server draws the ornament complete; the dash and the fade are applied by script, so a visitor without it, or
 * with reduced motion, sees finished gilding rather than an empty frame. `scrub` ties the drawing to the scroll
 * position across the element instead of playing it once.
 */
export function Draw({
  children,
  className = '',
  scrub = false,
  duration = 1.6,
}: {
  children: ReactNode;
  className?: string;
  scrub?: boolean;
  duration?: number;
}) {
  const ref = useGsapScope<HTMLDivElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    const lines = root.querySelectorAll<SVGElement>('[data-draw]');
    const gilt = root.querySelectorAll<SVGElement | HTMLElement>('[data-gild]');
    if (!lines.length && !gilt.length) return;
    const tl = gsap.timeline({
      scrollTrigger: scrub
        ? { trigger: root, start: 'top 85%', end: 'bottom 40%', scrub: 0.6 }
        : { trigger: root, start: 'top 85%', once: true },
    });
    if (lines.length) {
      tl.fromTo(
        lines,
        { strokeDasharray: 1, strokeDashoffset: 1 },
        {
          strokeDashoffset: 0,
          duration,
          ease: 'power2.inOut',
          stagger: { amount: Math.min(1.2, lines.length * 0.04) },
          clearProps: scrub ? undefined : 'strokeDasharray,strokeDashoffset',
        },
      );
    }
    if (gilt.length) {
      tl.from(gilt, { opacity: 0, duration: duration * 0.6, ease: 'power1.out', stagger: 0.05 }, lines.length ? '-=0.6' : 0);
    }
  }, [scrub, duration]);
  return (
    <div ref={ref} className={`dc-draw ${className}`.trim()}>
      {children}
    </div>
  );
}
