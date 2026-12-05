import { useState } from 'react';
import type { ReactNode } from 'react';
import { BackgroundVideo } from './BackgroundVideo';
import { useGsapScope } from './useGsapScope';
import type { PmcMediaId } from '../media';
import { PIN_QUERY, STEP_CURRENT_EVENT } from './prefers';

export interface PinnedStep {
  id: string;
  media: PmcMediaId;
  content: ReactNode;
}

/**
 * A pinned scene that steps through its items, crossfading media and copy.
 *
 * Server HTML, no-JS and reduced motion: the steps are stacked vertically, each
 * with its media above its copy. With motion allowed and room to fit, the root gains `.is-pinned`
 * (CSS stacks the steps on top of each other at 100vh) and a scrubbed
 * ScrollTrigger pins it for one viewport of scroll per step, on screens at least
 * 768 x 700 only (`PIN_QUERY`); smaller ones keep the stacked layout.
 */
export function PinnedSteps({ steps, className = '' }: { steps: PinnedStep[]; className?: string }) {
  const [pinned, setPinned] = useState(false);
  const [current, setCurrent] = useState(0);
  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced || steps.length < 2) return;
    const els = Array.from(root.querySelectorAll<HTMLElement>('.pin-step'));
    // Pin only where a step's content fits one screen: below this the stacked
    // server layout stays as it is (nothing clipped, nothing hidden).
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      root.classList.add('is-pinned');
      setPinned(true);
      gsap.set(els.slice(1), { opacity: 0 });
      let last = 0;
      const tl = gsap.timeline({
        defaults: { ease: 'none' },
        scrollTrigger: {
          trigger: root,
          start: 'top top',
          end: () => `+=${(els.length - 1) * 100}%`,
          scrub: true,
          pin: true,
          anticipatePin: 1,
          invalidateOnRefresh: true,
          onUpdate: (self) => {
            const idx = Math.min(els.length - 1, Math.round(self.progress * (els.length - 1)));
            if (idx === last) return;
            last = idx;
            setCurrent(idx);
            // Lets a RedactReveal inside that step play now that it is on screen.
            els[idx]?.dispatchEvent(new CustomEvent(STEP_CURRENT_EVENT));
          },
        },
      });
      els.forEach((el, i) => {
        if (i === 0) return;
        tl.to(els[i - 1]!, { opacity: 0, duration: 0.35 }, i - 0.35).to(el, { opacity: 1, duration: 0.35 }, i - 0.35);
      });
      tl.to({}, { duration: 0.4 });
      return () => {
        root.classList.remove('is-pinned');
        setPinned(false);
        setCurrent(0);
        gsap.set(els, { clearProps: 'opacity' });
      };
    });
    return () => mm.revert();
  }, [steps.map((s) => s.id).join('|')]);

  return (
    <section ref={ref} className={`pin ${className}`.trim()}>
      {steps.map((s, i) => (
        <div
          className="pin-step"
          id={s.id}
          key={s.id}
          // While pinned, only the current step is reachable; stacked (no JS,
          // reduced motion) every step is normal content.
          {...(pinned && i !== current ? { inert: true, 'aria-hidden': true } : {})}
        >
          <BackgroundVideo media={s.media} priority={i === 0} paused={pinned && i !== current} />
          <div className="pin-copy">{s.content}</div>
        </div>
      ))}
    </section>
  );
}
