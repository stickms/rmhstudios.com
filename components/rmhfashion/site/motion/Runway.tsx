import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';
import { PIN_QUERY } from './prefers';

/**
 * The runway: a row of looks that walks past while the section holds still. With motion allowed on a large
 * screen the section pins and vertical scroll drives the row sideways (scrubbed), each frame swaying a little
 * as it passes the centre. Everywhere else (server HTML, no JS, reduced motion, phones) it is a native
 * horizontal scroller with scroll-snap, so every look is reachable by swipe, trackpad or keyboard.
 *
 * Direction-aware: in a right-to-left document the row walks the other way.
 */
export function Runway({ children, label, className = '' }: { children: ReactNode; label: string; className?: string }) {
  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = ref.current;
    const track = root?.querySelector<HTMLElement>('.runway-track');
    if (!root || !track || reduced) return;
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      root.classList.add('is-pinned');
      const rtl = getComputedStyle(root).direction === 'rtl';
      const distance = () => Math.max(0, track.scrollWidth - root.clientWidth);
      const tween = gsap.to(track, {
        x: () => (rtl ? distance() : -distance()),
        ease: 'none',
        scrollTrigger: {
          trigger: root,
          start: 'top top',
          end: () => `+=${distance()}`,
          scrub: 0.5,
          pin: true,
          anticipatePin: 1,
          invalidateOnRefresh: true,
        },
      });
      const items = Array.from(track.children) as HTMLElement[];
      for (const item of items) {
        gsap.fromTo(
          item,
          { rotateY: rtl ? -14 : 14 },
          {
            rotateY: rtl ? 14 : -14,
            ease: 'none',
            scrollTrigger: {
              trigger: item,
              containerAnimation: tween,
              start: rtl ? 'right left' : 'left right',
              end: rtl ? 'left right' : 'right left',
              scrub: true,
            },
          },
        );
      }
      return () => {
        root.classList.remove('is-pinned');
        gsap.set([track, ...items], { clearProps: 'all' });
      };
    });
    return () => mm.revert();
  });

  return (
    <section ref={ref} className={`runway ${className}`.trim()} aria-label={label} data-own-motion>
      {/* A labelled scroller is focusable so the keyboard can scroll it where it is not pinned. */}
      <div className="runway-viewport" tabIndex={0} role="group" aria-label={label}>
        <div className="runway-track">{children}</div>
      </div>
    </section>
  );
}
