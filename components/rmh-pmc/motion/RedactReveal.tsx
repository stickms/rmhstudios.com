import { createElement, type RefObject } from 'react';
import { useGsapScope } from './useGsapScope';

/**
 * The signature motion: a statement set in display type under solid white bars
 * that slide off line by line as it enters (stagger 90ms, 600ms, power3.out).
 *
 * The server HTML is plain readable text. The bars are created by JS after
 * hydration and only when motion is allowed, so nothing is ever hidden before
 * scripts run, and reduced motion gets no bars at all.
 */
export function RedactReveal({
  text,
  as = 'h2',
  className = '',
}: {
  text: string;
  as?: 'h1' | 'h2' | 'h3' | 'p' | 'div';
  className?: string;
}) {
  const lines = text.split('\n');
  const ref: RefObject<HTMLElement | null> = useGsapScope<HTMLElement>(
    ({ gsap, reduced }): void | (() => void) => {
      const root = ref.current;
      if (!root || reduced) return;
      const makeBars = (): { bars: HTMLElement[] } => {
        const bars = Array.from(root.querySelectorAll<HTMLElement>('.rx-line')).map((line) => {
          const bar = document.createElement('span');
          bar.className = 'rx-bar';
          bar.setAttribute('aria-hidden', 'true');
          line.appendChild(bar);
          return bar;
        });
        return { bars };
      };
      const slide = { xPercent: getComputedStyle(root).direction === 'rtl' ? -101 : 101, duration: 0.6, ease: 'power3.out', stagger: 0.09 };

      const { bars } = makeBars();
      gsap.to(bars, { ...slide, scrollTrigger: { trigger: root, start: 'top 85%', once: true } });
      return () => bars.forEach((b) => b.remove());
    },
    [text],
  );
  return createElement(
    as,
    { ref, className: `rx ${className}`.trim() },
    lines.map((line, i) => (
      <span className="rx-line" key={i}>
        {line}
      </span>
    )),
  );
}
