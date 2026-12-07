/**
 * The landing hero: the Carceri plate engraves itself in, then — on screens with room, motion allowed — the scene
 * pins and the scroll climbs the stair into the vault. Each depth layer scales about the vanishing point at its own
 * rate (the near portal passes overhead first), the light at the far end opens, and the six rungs of the method
 * take the ink one by one, in the plate and in the list beside it.
 *
 * Server HTML, no JS, small screens and reduced motion: the plate sits above the headline and the six rungs are an
 * ordinary list. Nothing is hidden before script runs.
 */
import { useState } from 'react';
import type { ReactNode } from 'react';
import { CarceriScene } from './CarceriScene';
import { useGsapScope } from '../motion/useGsapScope';
import { PIN_QUERY } from '../motion/prefers';
import { roman } from '../site/ornament';

export interface HeroRung {
  name: string;
  line: string;
}

export function CarceriHero({
  kicker,
  title,
  lede,
  actions,
  status,
  rungsLabel,
  rungs,
}: {
  kicker: string;
  title: string;
  lede: string;
  actions: ReactNode;
  status?: ReactNode;
  rungsLabel: string;
  rungs: HeroRung[];
}) {
  const [active, setActive] = useState(-1);
  const [pinned, setPinned] = useState(false);

  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    const strokes = Array.from(root.querySelectorAll<SVGGeometryElement>('.lx-scene .lx-draw'));
    gsap.set(strokes, { strokeDasharray: 1, strokeDashoffset: 1 });
    const intro = gsap.timeline({ defaults: { ease: 'power2.inOut' } });
    intro
      .to(root.querySelectorAll('.lx-scene__far .lx-draw'), { strokeDashoffset: 0, duration: 1.6, stagger: 0.04 }, 0)
      .to(root.querySelectorAll('.lx-scene__mid .lx-draw'), { strokeDashoffset: 0, duration: 1.8, stagger: 0.02 }, 0.25)
      .to(root.querySelectorAll('.lx-scene__near .lx-draw'), { strokeDashoffset: 0, duration: 1.4, stagger: 0.05 }, 0.6)
      .from(root.querySelectorAll('.lx-scene__shade'), { opacity: 0, duration: 1.2, ease: 'none' }, 0.9)
      .from(
        root.querySelectorAll('[data-hero-rise]'),
        { y: 28, opacity: 0, duration: 0.9, ease: 'power3.out', stagger: 0.1 },
        0.3,
      );

    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      setPinned(true);
      const svgOrigin = '800 400';
      const tl = gsap.timeline({
        defaults: { ease: 'none' },
        scrollTrigger: {
          trigger: root,
          start: 'top top',
          end: '+=260%',
          scrub: 0.6,
          pin: root.querySelector<HTMLElement>('.lx-hero__stage'),
          anticipatePin: 1,
          invalidateOnRefresh: true,
          onUpdate: (self) => {
            const p = self.progress;
            const idx = p < 0.14 ? -1 : Math.min(rungs.length - 1, Math.floor(((p - 0.14) / 0.8) * rungs.length));
            setActive((prev) => (prev === idx ? prev : idx));
          },
        },
      });
      tl.to(root.querySelector('.lx-scene__near'), { scale: 2.6, opacity: 0.18, svgOrigin, duration: 1 }, 0)
        .to(root.querySelector('.lx-scene__mid'), { scale: 1.85, y: 90, svgOrigin, duration: 1 }, 0)
        .to(root.querySelector('.lx-scene__far'), { scale: 1.4, svgOrigin, duration: 1 }, 0)
        .to(root.querySelector('.lx-hero__copy'), { yPercent: -18, opacity: 0, duration: 0.3 }, 0.12)
        .fromTo(root.querySelector('.lx-hero__rungs'), { xPercent: 6 }, { xPercent: 0, duration: 0.25 }, 0.1)
        .to(root.querySelector('.lx-hero__veil'), { opacity: 0.55, duration: 1 }, 0);
      return () => {
        setPinned(false);
        setActive(-1);
      };
    });
    return () => mm.revert();
  });

  return (
    <section ref={ref} className={`lx-hero${pinned ? ' is-pinned' : ''}`} aria-labelledby="lx-hero-title">
      <div className="lx-hero__stage">
        <div className="lx-hero__scene">
          <CarceriScene activeRung={active} />
          <div className="lx-hero__veil" aria-hidden />
        </div>
        <div className="lx-hero__copy">
          <p className="lx-kicker" data-hero-rise>
            {kicker}
          </p>
          <h1 id="lx-hero-title" className="lx-display" data-hero-rise>
            {title}
          </h1>
          <p className="lx-lede" data-hero-rise>
            {lede}
          </p>
          <div className="lx-actions" data-hero-rise>
            {actions}
          </div>
          {status ? (
            <p className="lx-hero__status" data-hero-rise>
              {status}
            </p>
          ) : null}
        </div>
        <ol className="lx-hero__rungs" aria-label={rungsLabel}>
          {rungs.map((r, i) => (
            <li
              key={r.name}
              className={`lx-hero__rung${i === active ? ' is-active' : ''}${i < active ? ' is-past' : ''}`}
              aria-current={pinned && i === active ? 'step' : undefined}
            >
              <span className="lx-hero__rung-num" aria-hidden>
                {roman(i + 1)}
              </span>
              <span className="lx-hero__rung-text">
                <span className="lx-hero__rung-name">{r.name}</span>
                <span className="lx-hero__rung-line">{r.line}</span>
              </span>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
