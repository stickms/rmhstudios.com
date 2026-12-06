import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';

/** Rises 24px and fades in once on enter. Static on the server and under reduced motion. */
export function Rise({ children, className = '' }: { children: ReactNode; className?: string }) {
  const ref = useGsapScope<HTMLDivElement>(({ gsap, reduced }) => {
    if (!ref.current || reduced) return;
    gsap.from(ref.current, {
      y: 24,
      opacity: 0,
      duration: 0.8,
      ease: 'power3.out',
      scrollTrigger: { trigger: ref.current, start: 'top 90%', once: true },
    });
  });
  return (
    <div ref={ref} className={className || undefined}>
      {children}
    </div>
  );
}
