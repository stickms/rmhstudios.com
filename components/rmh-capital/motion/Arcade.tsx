import type { ReactNode } from 'react';
import { useGsapScope } from './useGsapScope';
import { PIN_QUERY } from './prefers';

/**
 * An arcade you walk along: a row of niches that, pinned, slides sideways as the
 * page scrolls, each niche turning to face you as it passes the centre, while a
 * gilt thread runs along the cornice. Reverses in right-to-left languages.
 *
 * Server HTML, no-JS, reduced motion and small screens: a plain wrapping grid.
 * Keyboard focus inside the pinned row scrolls the page to the focused niche,
 * so tabbing never lands on something off screen.
 */
export function Arcade({
  children,
  className = '',
  label,
}: {
  children: ReactNode;
  className?: string;
  label?: string;
}) {
  const ref = useGsapScope<HTMLElement>(({ gsap, ScrollTrigger, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    const row = root.querySelector<HTMLElement>('.arcade-row');
    const fill = root.querySelector<HTMLElement>('.arcade-thread-fill');
    if (!row) return;
    const rtl = getComputedStyle(root).direction === 'rtl';
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      root.classList.add('is-pinned');
      const distance = () => Math.max(0, row.scrollWidth - root.clientWidth);
      const track = gsap.to(row, {
        x: () => (rtl ? distance() : -distance()),
        ease: 'none',
        scrollTrigger: {
          trigger: root,
          start: 'top top',
          end: () => `+=${distance()}`,
          scrub: 0.7,
          pin: true,
          anticipatePin: 1,
          invalidateOnRefresh: true,
        },
      });
      if (fill) {
        gsap.fromTo(
          fill,
          { scaleX: 0 },
          {
            scaleX: 1,
            ease: 'none',
            transformOrigin: rtl ? 'right center' : 'left center',
            scrollTrigger: { trigger: root, start: 'top top', end: () => `+=${distance()}`, scrub: 0.7 },
          },
        );
      }
      if (!rtl) {
        for (const niche of Array.from(row.children) as HTMLElement[]) {
          gsap.fromTo(
            niche,
            { rotateY: -22, scale: 0.92 },
            {
              rotateY: 0,
              scale: 1,
              ease: 'none',
              scrollTrigger: {
                trigger: niche,
                containerAnimation: track,
                start: 'left 95%',
                end: 'left 45%',
                scrub: true,
              },
            },
          );
        }
      }
      const onFocus = (e: FocusEvent) => {
        const st = track.scrollTrigger;
        const niche = (e.target as HTMLElement).closest<HTMLElement>('.arcade-row > *');
        if (!st || !niche) return;
        const offset = rtl ? row.scrollWidth - niche.offsetLeft - niche.offsetWidth : niche.offsetLeft;
        const ratio = Math.min(1, Math.max(0, (offset - root.clientWidth * 0.3) / Math.max(1, distance())));
        window.scrollTo({ top: st.start + ratio * (st.end - st.start) });
        ScrollTrigger.update();
      };
      row.addEventListener('focusin', onFocus);
      return () => {
        row.removeEventListener('focusin', onFocus);
        root.classList.remove('is-pinned');
      };
    });
    return () => mm.revert();
  });

  return (
    <section ref={ref} className={`arcade ${className}`.trim()} aria-label={label}>
      <div className="arcade-thread" aria-hidden="true">
        <span className="arcade-thread-fill" />
      </div>
      <div className="arcade-row">{children}</div>
    </section>
  );
}
