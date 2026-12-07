/**
 * A long, readable sequence beside a pinned Scala Regia figure. The steps scroll as normal document text (tables
 * and lists stay selectable and readable at any length); the figure column holds still for the whole sequence while
 * its treads take the ink as each step reaches the middle of the screen, and the step itself is inked in.
 *
 * Server HTML, no JS, narrow screens and reduced motion: the figure is a small plate above the steps, which are
 * all fully drawn. Nothing waits on script.
 */
import { useState } from 'react';
import type { ReactNode } from 'react';
import { ScalaFigure } from './ScalaFigure';
import { useGsapScope } from '../motion/useGsapScope';
import { MOTION_QUERY, PIN_QUERY } from '../motion/prefers';
import { roman } from '../site/ornament';

export interface StairStep {
  id: string;
  title: string;
  body: ReactNode;
}

export function PinnedStair({ steps, label }: { steps: StairStep[]; label: string }) {
  const [active, setActive] = useState(0);
  const ref = useGsapScope<HTMLElement>(
    ({ gsap, ScrollTrigger, reduced }) => {
      const root = ref.current;
      if (!root || reduced) return;
      const els = Array.from(root.querySelectorAll<HTMLElement>('.lx-stair__step'));
      const mm = gsap.matchMedia();
      mm.add(PIN_QUERY, () => {
        ScrollTrigger.create({
          trigger: root,
          start: 'top top+=72',
          end: 'bottom bottom',
          pin: root.querySelector<HTMLElement>('.lx-stair__figure'),
          pinSpacing: false,
          invalidateOnRefresh: true,
        });
      });
      mm.add(MOTION_QUERY, () => {
        els.forEach((el, i) => {
          ScrollTrigger.create({
            trigger: el,
            start: 'top 55%',
            end: 'bottom 55%',
            onToggle: (self) => {
              if (self.isActive) setActive(i);
            },
          });
          gsap.from(el.querySelectorAll('[data-rise]'), {
            y: 22,
            opacity: 0,
            duration: 0.7,
            ease: 'power3.out',
            stagger: 0.08,
            scrollTrigger: { trigger: el, start: 'top 85%', once: true },
          });
        });
        return () => setActive(0);
      });
      return () => mm.revert();
    },
    [steps.length],
  );

  return (
    <section ref={ref} className="lx-stair" aria-label={label}>
      <div className="lx-stair__figure">
        <ScalaFigure steps={steps.length} active={active} />
      </div>
      <ol className="lx-stair__steps">
        {steps.map((s, i) => (
          <li key={s.id} id={s.id} className={`lx-stair__step${i === active ? ' is-active' : ''}`}>
            <h2 className="lx-stair__title" data-rise>
              <span className="lx-stair__num" aria-hidden>
                {roman(i + 1)}
              </span>
              {s.title}
            </h2>
            <div className="lx-stair__body" data-rise>
              {s.body}
            </div>
          </li>
        ))}
      </ol>
    </section>
  );
}
