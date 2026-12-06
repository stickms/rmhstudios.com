import { useState } from 'react';
import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';
import { PIN_QUERY } from './prefers';

export interface Chapter {
  id: string;
  /** The large inscription beside the copy: a year, a numeral. */
  mark: string;
  content: ReactNode;
}

/**
 * A pinned scene that turns through its chapters like the pages of a ledger:
 * the inscription on one side swaps with a rise, the copy crossfades, and a
 * gilt thread fills down the margin.
 *
 * Server HTML, no-JS, reduced motion and small screens: the chapters are
 * stacked, each a normal block. With motion allowed and room to fit
 * (`PIN_QUERY`) the root gains `.is-pinned` (CSS stacks the chapters in one
 * screen) and a scrubbed ScrollTrigger pins it for one screen of scroll per
 * chapter. While pinned only the current chapter is reachable.
 */
export function Chapters({
  chapters,
  className = '',
  label,
}: {
  chapters: Chapter[];
  className?: string;
  label?: string;
}) {
  const [pinned, setPinned] = useState(false);
  const [current, setCurrent] = useState(0);
  const ref = useGsapScope<HTMLElement>(
    ({ gsap, reduced }) => {
      const root = ref.current;
      if (!root || reduced || chapters.length < 2) return;
      const steps = Array.from(root.querySelectorAll<HTMLElement>('.ch-step'));
      const fill = root.querySelector<HTMLElement>('.ch-thread-fill');
      const mm = gsap.matchMedia();
      mm.add(PIN_QUERY, () => {
        root.classList.add('is-pinned');
        setPinned(true);
        gsap.set(steps.slice(1), { autoAlpha: 0 });
        let last = 0;
        const tl = gsap.timeline({
          defaults: { ease: 'none' },
          scrollTrigger: {
            trigger: root,
            start: 'top top',
            end: () => `+=${(steps.length - 1) * 100}%`,
            scrub: 0.6,
            pin: true,
            anticipatePin: 1,
            invalidateOnRefresh: true,
            onUpdate: (self) => {
              const idx = Math.min(steps.length - 1, Math.round(self.progress * (steps.length - 1)));
              if (idx === last) return;
              last = idx;
              setCurrent(idx);
            },
          },
        });
        if (fill)
          tl.fromTo(
            fill,
            { scaleY: 0 },
            { scaleY: 1, duration: steps.length - 1 + 0.4, transformOrigin: 'top center' },
            0,
          );
        steps.forEach((el, i) => {
          if (i === 0) return;
          const prev = steps[i - 1]!;
          const at = i - 0.45;
          tl.to(prev, { autoAlpha: 0, duration: 0.4 }, at)
            .to(prev.querySelector('.ch-mark'), { yPercent: -40, duration: 0.4 }, at)
            .fromTo(el, { autoAlpha: 0 }, { autoAlpha: 1, duration: 0.4 }, at)
            .fromTo(el.querySelector('.ch-mark'), { yPercent: 40 }, { yPercent: 0, duration: 0.4 }, at)
            .fromTo(el.querySelector('.ch-copy'), { y: 40 }, { y: 0, duration: 0.4 }, at);
        });
        tl.to({}, { duration: 0.4 });
        return () => {
          root.classList.remove('is-pinned');
          setPinned(false);
          setCurrent(0);
          gsap.set(steps, { clearProps: 'all' });
        };
      });
      return () => mm.revert();
    },
    [chapters.map((c) => c.id).join('|')],
  );

  return (
    <section ref={ref} className={`chapters ${className}`.trim()} aria-label={label}>
      <div className="ch-thread" aria-hidden="true">
        <span className="ch-thread-fill" />
      </div>
      {chapters.map((c, i) => (
        <article
          className="ch-step"
          id={c.id}
          key={c.id}
          {...(pinned && i !== current ? { inert: true, 'aria-hidden': true } : {})}
        >
          <p className="ch-mark">{c.mark}</p>
          <div className="ch-copy">{c.content}</div>
        </article>
      ))}
    </section>
  );
}
