import type { ElementType, ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';

/**
 * The plate being engraved: every stroke marked `.lx-draw` inside draws itself in, in document order, once the
 * block nears the viewport; `[data-rise]` children then rise 24px into place, staggered.
 *
 * Server HTML, no JS and reduced motion: every stroke and line is simply there. The start states are set in a
 * layout effect, so nothing flashes on the way in.
 */
export function Engrave({
  as: Tag = 'div',
  className,
  children,
  start = 'top 82%',
  duration = 1.6,
  id,
}: {
  as?: ElementType;
  className?: string;
  children: ReactNode;
  start?: string;
  duration?: number;
  id?: string;
}) {
  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    const strokes = Array.from(root.querySelectorAll<SVGGeometryElement>('.lx-draw'));
    const risers = Array.from(root.querySelectorAll<HTMLElement>('[data-rise]'));
    const tl = gsap.timeline({ scrollTrigger: { trigger: root, start, once: true } });
    if (strokes.length) {
      gsap.set(strokes, { strokeDasharray: 1, strokeDashoffset: 1 });
      tl.to(strokes, { strokeDashoffset: 0, duration, ease: 'power2.inOut', stagger: { amount: duration * 0.6 } }, 0);
    }
    if (risers.length) {
      tl.from(
        risers,
        { y: 24, opacity: 0, duration: 0.8, ease: 'power3.out', stagger: 0.09 },
        strokes.length ? 0.2 : 0,
      );
    }
  });
  return (
    <Tag ref={ref} className={className} id={id}>
      {children}
    </Tag>
  );
}
