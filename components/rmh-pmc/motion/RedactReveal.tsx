import { createElement, type RefObject } from 'react';
import { useGsapScope } from './useGsapScope';
import { PIN_QUERY, STACK_QUERY, STEP_CURRENT_EVENT } from './prefers';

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
      const makeBars = (): { bars: HTMLElement[]; remove: () => void } => {
        const bars = Array.from(root.querySelectorAll<HTMLElement>('.rx-line')).map((line) => {
          const bar = document.createElement('span');
          bar.className = 'rx-bar';
          bar.setAttribute('aria-hidden', 'true');
          line.appendChild(bar);
          return bar;
        });
        return { bars, remove: () => bars.forEach((b) => b.remove()) };
      };
      const slide = { xPercent: 101, duration: 0.6, ease: 'power3.out', stagger: 0.09 };

      // Reveal as the title scrolls into view.
      const onScroll = (): (() => void) => {
        const { bars, remove } = makeBars();
        gsap.to(bars, { ...slide, scrollTrigger: { trigger: root, start: 'top 85%', once: true } });
        return remove;
      };

      // A later step of a pinned scene is invisible (opacity 0, stacked on the
      // first) until the pin makes it current, so scroll position says nothing
      // about when it appears: reveal on the pin's event instead.
      const step = root.closest<HTMLElement>('.pin-step');
      if (!step || !step.previousElementSibling) return onScroll();
      const mm = gsap.matchMedia();
      mm.add(PIN_QUERY, () => {
        const { bars, remove } = makeBars();
        const tween = gsap.to(bars, { ...slide, paused: true });
        const play = () => {
          if (tween.progress() === 0) tween.play();
        };
        step.addEventListener(STEP_CURRENT_EVENT, play);
        return () => {
          step.removeEventListener(STEP_CURRENT_EVENT, play);
          remove();
        };
      });
      mm.add(STACK_QUERY, onScroll);
      return () => mm.revert();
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
