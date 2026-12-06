import { useState } from 'react';
import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';
import { PIN_QUERY } from './prefers';

export interface SceneStep {
  id: string;
  content: ReactNode;
}

/**
 * A pinned scene: the section holds still while the scroll steps through its copy and scrubs the drawing beside it.
 *
 * Server HTML, no script, reduced motion and small screens: the drawing (`aside(-1)`, "every step at once") sits above
 * the steps, which are stacked as ordinary content. Where `PIN_QUERY` matches, the root gains `.is-pinned` (CSS lays
 * the drawing and the steps side by side and stacks the steps in one place), a scrubbed ScrollTrigger pins it for
 * one viewport of scroll per step, and the drawing is re-rendered for the current step. The scrub also writes the
 * scene's progress to `--dc-p` (0…1) on the root, which the drawings read in CSS for their continuous motion — a
 * busbar filling, a camera dollying down the nave — without a frame loop of their own.
 */
export function PinnedScene({
  steps,
  aside,
  className = '',
  label,
}: {
  steps: SceneStep[];
  aside?: (current: number) => ReactNode;
  className?: string;
  /** The scene's accessible name. */
  label: string;
}) {
  const [pinned, setPinned] = useState(false);
  const [current, setCurrent] = useState(0);
  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced || steps.length < 2) return;
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      const els = Array.from(root.querySelectorAll<HTMLElement>('.dc-pin-step'));
      root.classList.add('is-pinned');
      setPinned(true);
      gsap.set(els.slice(1), { autoAlpha: 0, y: 40 });
      let last = 0;
      const tl = gsap.timeline({
        defaults: { ease: 'none' },
        scrollTrigger: {
          trigger: root,
          start: 'top top',
          end: () => `+=${(els.length - 1) * 100}%`,
          scrub: 0.5,
          pin: true,
          anticipatePin: 1,
          invalidateOnRefresh: true,
          onUpdate: (self) => {
            root.style.setProperty('--dc-p', self.progress.toFixed(4));
            const idx = Math.min(els.length - 1, Math.round(self.progress * (els.length - 1)));
            if (idx === last) return;
            last = idx;
            setCurrent(idx);
          },
        },
      });
      els.forEach((el, i) => {
        if (i === 0) return;
        tl.to(els[i - 1]!, { autoAlpha: 0, y: -40, duration: 0.3 }, i - 0.35).to(
          el,
          { autoAlpha: 1, y: 0, duration: 0.3 },
          i - 0.3,
        );
      });
      tl.to({}, { duration: 0.3 });
      return () => {
        root.classList.remove('is-pinned');
        root.style.removeProperty('--dc-p');
        setPinned(false);
        setCurrent(0);
      };
    });
    return () => mm.revert();
  }, [steps.map((s) => s.id).join('|')]);

  return (
    <section ref={ref} className={`dc-pin ${className}`.trim()} aria-label={label}>
      <div className="dc-pin-frame">
        {aside ? <div className="dc-pin-aside">{aside(pinned ? current : -1)}</div> : null}
        <ol className="dc-pin-steps">
          {steps.map((s, i) => (
            <li
              className="dc-pin-step"
              id={s.id}
              key={s.id}
              data-current={pinned && i === current ? 'true' : undefined}
              // While pinned only the current step is reachable; stacked, every step is ordinary content.
              {...(pinned && i !== current ? { inert: true, 'aria-hidden': true } : {})}
            >
              {s.content}
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
