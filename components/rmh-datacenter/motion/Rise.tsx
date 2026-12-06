import type { ElementType, ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';

/**
 * Rises 28px out of a soft blur once on enter. With `stagger`, its direct children rise one after another instead
 * (a row of cartouches, an arcade of chapels). Static on the server and under reduced motion.
 */
export function Rise({
  children,
  className = '',
  stagger = false,
  as: Tag = 'div',
}: {
  children: ReactNode;
  className?: string;
  stagger?: boolean;
  as?: ElementType;
}) {
  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    const targets = stagger ? Array.from(root.children) : root;
    gsap.from(targets, {
      y: 28,
      opacity: 0,
      filter: 'blur(6px)',
      duration: 0.9,
      ease: 'power3.out',
      stagger: stagger ? 0.09 : 0,
      clearProps: 'filter',
      scrollTrigger: { trigger: root, start: 'top 88%', once: true },
    });
  });
  return (
    <Tag ref={ref} className={className || undefined}>
      {children}
    </Tag>
  );
}
