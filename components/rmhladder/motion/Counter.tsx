import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useGsapScope } from './useGsapScope';

/**
 * A figure that counts up to its value once, as it enters. The server and reduced motion print the value itself, so
 * the number is right before (and without) any script.
 */
export function Counter({ value, className }: { value: number; className?: string }) {
  const { number } = useLocaleFormat();
  const ref = useGsapScope<HTMLSpanElement>(
    ({ gsap, reduced }) => {
      const el = ref.current;
      if (!el || reduced || value <= 0) return;
      // Write into React's own text node (never replace it), so a later render still finds the node it owns.
      const node = el.firstChild;
      if (!node || node.nodeType !== Node.TEXT_NODE) return;
      const write = (n: number) => {
        node.nodeValue = number(n);
      };
      const box = { n: 0 };
      write(0);
      gsap.to(box, {
        n: value,
        duration: 1.4,
        ease: 'power2.out',
        scrollTrigger: { trigger: el, start: 'top 92%', once: true },
        onUpdate: () => write(Math.round(box.n)),
        onComplete: () => write(value),
      });
      return () => write(value);
    },
    [value, number],
  );
  return (
    <span ref={ref} className={className}>
      {number(value)}
    </span>
  );
}
