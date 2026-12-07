import { useEffect, useLayoutEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import { gsap } from './gsap';
import { PIN_QUERY } from './prefers';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

/**
 * The procession: the fleet drives past the reviewing stand.
 *
 * Server HTML, small screens and reduced motion get the plain line-up: a
 * wrapping row of bodies, each captioned. On a screen that can pin, the section
 * holds still while the row drives across it, nose first, wheels turning in
 * step with the distance covered (one turn per wheel circumference), and the
 * reviewing stand's frame stays put in the middle. Scrubbed: scroll back and
 * the procession reverses. The row is laid out left to right in every language,
 * since a procession has a direction of travel, not a reading order.
 */
export function Procession({ head, children }: { head: ReactNode; children: ReactNode }) {
  const ref = useRef<HTMLElement>(null);
  useIsoLayoutEffect(() => {
    const root = ref.current;
    if (!root) return;
    const mm = gsap.matchMedia(root);
    mm.add(PIN_QUERY, () => {
      const track = root.querySelector<HTMLElement>('.rmhc-proc-track');
      if (!track) return;
      root.classList.add('is-pinned');
      const travel = () => Math.max(0, track.scrollWidth - root.clientWidth);
      const wheel = root.querySelector<SVGGElement>('[data-spin]');
      const turns = () => {
        const r = (wheel?.getBoundingClientRect().width ?? 40) / 2;
        return travel() / (2 * Math.PI * Math.max(r, 4));
      };
      const tl = gsap.timeline({
        scrollTrigger: {
          trigger: root,
          start: 'top top',
          end: () => `+=${travel() * 1.1}`,
          pin: true,
          scrub: 0.6,
          invalidateOnRefresh: true,
        },
      });
      tl.fromTo(track, { x: 0 }, { x: () => -travel(), ease: 'none' }, 0);
      tl.fromTo(
        track.querySelectorAll('[data-spin]'),
        { rotation: 0 },
        { rotation: () => -360 * turns(), ease: 'none', transformOrigin: '50% 50%' },
        0,
      );
      return () => root.classList.remove('is-pinned');
    });
    return () => mm.revert();
  }, []);

  return (
    <section ref={ref} className="rmhc-proc">
      <div className="rmhc-wrap">{head}</div>
      <div className="rmhc-proc-stage">
        <div className="rmhc-proc-stand" aria-hidden="true" />
        <ul className="rmhc-proc-track">{children}</ul>
      </div>
    </section>
  );
}
