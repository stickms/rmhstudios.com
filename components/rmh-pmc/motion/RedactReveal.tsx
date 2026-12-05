import { createElement } from 'react';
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
  const ref = useGsapScope<HTMLElement>(({ gsap, ScrollTrigger, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    const els = Array.from(root.querySelectorAll<HTMLElement>('.rx-line'));
    const bars = els.map((line) => {
      const bar = document.createElement('span');
      bar.className = 'rx-bar';
      bar.setAttribute('aria-hidden', 'true');
      line.appendChild(bar);
      return bar;
    });
    gsap.to(bars, {
      xPercent: 101,
      duration: 0.6,
      ease: 'power3.out',
      stagger: 0.09,
      scrollTrigger: { trigger: root, start: 'top 85%', once: true },
    });
    return () => {
      bars.forEach((b) => b.remove());
    };
  });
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
