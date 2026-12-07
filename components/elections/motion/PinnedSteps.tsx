import { useState } from 'react';
import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';
import { PIN_QUERY, barOffset } from './prefers';

export interface Step {
  id: string;
  /** The picture side (an ornament, a numeral, a diagram); decorative. */
  figure: ReactNode;
  content: ReactNode;
}

/**
 * A pinned scene that steps through its items while the page holds still.
 *
 * Server HTML, phones, short windows and reduced motion: the steps stacked, all
 * readable. With room and motion (`PIN_QUERY`) the root gains `.is-pinned` (CSS
 * stacks the steps in one frame), a scrubbed ScrollTrigger pins it for most of a
 * viewport per step, the figure turns in and the copy rises; only the current
 * step is reachable by keyboard and screen readers while pinned.
 */
export function PinnedSteps({ steps, className = '', label }: { steps: Step[]; className?: string; label?: string }) {
  const [pinned, setPinned] = useState(false);
  const [current, setCurrent] = useState(0);
  const ref = useGsapScope<HTMLElement>(
    ({ gsap, reduced }) => {
      const root = ref.current;
      if (!root || reduced || steps.length < 2) return;
      const mm = gsap.matchMedia();
      mm.add(PIN_QUERY, () => {
        const els = Array.from(root.querySelectorAll<HTMLElement>('.el-steps__step'));
        root.classList.add('is-pinned');
        setPinned(true);
        gsap.set(els.slice(1), { autoAlpha: 0 });
        let last = 0;
        const tl = gsap.timeline({
          defaults: { ease: 'none' },
          scrollTrigger: {
            trigger: root,
            start: () => `top top+=${barOffset()}`,
            end: () => `+=${(els.length - 1) * 80}%`,
            scrub: 0.5,
            pin: true,
            anticipatePin: 1,
            invalidateOnRefresh: true,
            onUpdate: (self) => {
              const idx = Math.min(els.length - 1, Math.round(self.progress * (els.length - 1)));
              if (idx !== last) {
                last = idx;
                setCurrent(idx);
              }
            },
          },
        });
        els.forEach((el, i) => {
          if (i === 0) return;
          const prev = els[i - 1]!;
          tl.to(prev, { autoAlpha: 0, duration: 0.3 }, i - 0.4)
            .fromTo(el, { autoAlpha: 0 }, { autoAlpha: 1, duration: 0.3 }, i - 0.3)
            .fromTo(
              el.querySelector('.el-steps__figure'),
              { rotation: -25, scale: 0.7 },
              { rotation: 0, scale: 1, duration: 0.5, ease: 'back.out(1.4)' },
              i - 0.3,
            )
            .fromTo(el.querySelector('.el-steps__copy'), { y: 40 }, { y: 0, duration: 0.4, ease: 'power2.out' }, i - 0.25);
        });
        tl.to({}, { duration: 0.3 });
        return () => {
          root.classList.remove('is-pinned');
          setPinned(false);
          setCurrent(0);
          gsap.set(els, { clearProps: 'opacity,visibility' });
        };
      });
      return () => mm.revert();
    },
    [steps.map((s) => s.id).join('|')],
  );

  return (
    <section ref={ref} className={`el-steps ${className}`.trim()} aria-label={label}>
      <div className="el-steps__stage">
        {steps.map((s, i) => (
          <div
            className="el-steps__step"
            id={s.id}
            key={s.id}
            {...(pinned && i !== current ? { inert: true, 'aria-hidden': true } : {})}
          >
            <div className="el-steps__figure" aria-hidden>
              {s.figure}
            </div>
            <div className="el-steps__copy">{s.content}</div>
          </div>
        ))}
      </div>
      {pinned ? (
        <ol className="el-scene__dots" aria-hidden>
          {steps.map((s, i) => (
            <li key={s.id} data-on={i === current ? '' : undefined}>
              {String(i + 1)}
            </li>
          ))}
        </ol>
      ) : null}
    </section>
  );
}
