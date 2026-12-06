import { useState } from 'react';
import type { ReactNode } from 'react';
import type { gsap as Gsap } from 'gsap';
import { useGsapScope } from './useGsapScope';
import { PIN_QUERY } from './prefers';

export interface SceneStep {
  id: string;
  content: ReactNode;
}

export interface SceneBuild {
  /** The scrubbed timeline: step `i` is current at time `i` (and the whole thing lasts `steps - 1 + 0.6`). */
  tl: Gsap.core.Timeline;
  root: HTMLElement;
  gsap: typeof Gsap;
  steps: number;
}

/**
 * A pinned scene: the section holds still while the scroll scrubs through its steps.
 * The stage (an ornament, a record) stays on one side and changes with each step;
 * the steps' copy crossfades on the other.
 *
 * Server HTML, no-JS, reduced motion and small screens: the stage sits above the
 * steps and every step is ordinary content, one after another. With motion allowed
 * and a screen that fits a whole step (`PIN_QUERY`), the root gains `.is-pinned`,
 * pins for one viewport of scroll per step, and `onBuild` adds the stage's own
 * tweens to the same scrubbed timeline.
 */
export function PinnedScene({
  steps,
  stage,
  label,
  className = '',
  onBuild,
}: {
  steps: SceneStep[];
  stage: ReactNode;
  label: string;
  className?: string;
  onBuild?: (build: SceneBuild) => void;
}) {
  const [pinned, setPinned] = useState(false);
  const [current, setCurrent] = useState(0);
  const ref = useGsapScope<HTMLElement>(
    ({ gsap, reduced }) => {
      const root = ref.current;
      if (!root || reduced || steps.length < 2) return;
      const els = Array.from(root.querySelectorAll<HTMLElement>('.k-scene-step'));
      const mm = gsap.matchMedia();
      mm.add(PIN_QUERY, () => {
        root.classList.add('is-pinned');
        setPinned(true);
        gsap.set(els.slice(1), { autoAlpha: 0, y: 40 });
        let last = 0;
        const tl = gsap.timeline({
          defaults: { ease: 'none' },
          scrollTrigger: {
            trigger: root,
            start: 'top top',
            end: () => `+=${(els.length - 1) * 90}%`,
            scrub: 0.6,
            pin: true,
            anticipatePin: 1,
            invalidateOnRefresh: true,
            onUpdate: (self) => {
              const idx = Math.min(els.length - 1, Math.round(self.progress * (els.length - 1 + 0.6) - 0.3));
              const next = Math.max(0, idx);
              if (next === last) return;
              last = next;
              setCurrent(next);
            },
          },
        });
        els.forEach((el, i) => {
          if (i === 0) return;
          tl.to(els[i - 1]!, { autoAlpha: 0, y: -40, duration: 0.3 }, i - 0.35).to(
            el,
            { autoAlpha: 1, y: 0, duration: 0.3 },
            i - 0.2,
          );
        });
        onBuild?.({ tl, root, gsap, steps: els.length });
        tl.to({}, { duration: 0.6 }, els.length - 1);
        return () => {
          root.classList.remove('is-pinned');
          setPinned(false);
          setCurrent(0);
          gsap.set(els, { clearProps: 'opacity,visibility,transform' });
        };
      });
      return () => mm.revert();
    },
    [steps.map((s) => s.id).join('|')],
  );

  return (
    <section ref={ref} className={`k-scene ${className}`.trim()} aria-label={label}>
      <div className="k-scene-stage" aria-hidden="true">
        {stage}
      </div>
      <ol className="k-scene-steps">
        {steps.map((s, i) => (
          <li
            className="k-scene-step"
            key={s.id}
            id={s.id}
            data-current={pinned && i === current ? 'true' : undefined}
            {...(pinned && i !== current ? { inert: true, 'aria-hidden': true } : {})}
          >
            {s.content}
          </li>
        ))}
      </ol>
      <div className="k-scene-spine" aria-hidden="true">
        {steps.map((s, i) => (
          <span key={s.id} className="k-scene-tick" data-on={!pinned || i <= current ? 'true' : undefined} />
        ))}
      </div>
    </section>
  );
}
