/**
 * RMH PMC home: full-screen footage with the company line arriving word by
 * word, the mission under redaction bars, the five umbrellas on a ring, the
 * operations record with the latest statements, and a closing band.
 *
 * Everything is in the server HTML; scripts only add the motion.
 */
import { Fragment } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { PmcPostSummary } from '@/lib/rmh-pmc/newsroom';
import { useUmbrellas } from './capabilities';
import { ClosingBand, Cta, PmcLink, SectionRule } from './shared';
import { NewsroomList } from './NewsroomList';
import { BackgroundVideo } from './motion/BackgroundVideo';
import { Cylinder } from './motion/Cylinder';
import { RedactReveal } from './motion/RedactReveal';
import { Rise } from './motion/Rise';
import { Lines } from './motion/Lines';
import { Still } from './motion/Still';
import { THERMAL_DIM, useThermalReveal } from './motion/ThermalReveal';
import { useGsapScope } from './motion/useGsapScope';
import {
  HERO_COPY_DRIFT_VH,
  HERO_COPY_FADE_END,
  HERO_CUE_FADE_END,
  HERO_OUT_QUERY,
  HERO_PLATE_FROM,
  HERO_PLATE_SCALE,
  HERO_PLATE_TO,
} from './motion/hero-scroll-math';

function HeroLine({ lines }: { lines: string[] }) {
  const ref = useGsapScope<HTMLHeadingElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    gsap.from(root.querySelectorAll('.hero-word'), {
      opacity: 0,
      y: 28,
      duration: 0.7,
      ease: 'power3.out',
      stagger: 0.11,
      delay: 0.25,
    });
  });
  return (
    <h1 ref={ref} className="t-section hero-line">
      {lines.map((line) => (
        <span className="hero-row" key={line}>
          {line.split(' ').map((word, i) => (
            <Fragment key={`${word}-${i}`}>
              <span className="hero-word">{word}</span>{' '}
            </Fragment>
          ))}
        </span>
      ))}
    </h1>
  );
}

export function HomePage({ posts }: { posts: PmcPostSummary[] }) {
  const { t } = useTranslation('c-rmh-pmc');
  const umbrellas = useUmbrellas();
  // Scrubbed hand-off while the hero leaves: the media layer (.bgv: footage, poster and the thermal canvas, which
  // lives inside it) becomes an inset, slightly larger plate; the copy drifts up and fades; the cue goes first.
  // No pin and no added scroll length. Reduced motion or a narrow screen: nothing registers.
  const hero = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = hero.current;
    if (!root || reduced) return;
    const mm = gsap.matchMedia();
    mm.add(HERO_OUT_QUERY, () => {
      const media = root.querySelector('.bgv');
      const copy = root.querySelector('.home-hero-inner');
      const cue = root.querySelector('.home-cue');
      const tl = gsap.timeline({
        defaults: { ease: 'none' },
        scrollTrigger: { trigger: root, start: 'top top', end: 'bottom top', scrub: true },
      });
      if (media) {
        tl.fromTo(media, { clipPath: HERO_PLATE_FROM, scale: 1 }, { clipPath: HERO_PLATE_TO, scale: HERO_PLATE_SCALE, duration: 1 }, 0);
      }
      if (copy) tl.to(copy, { y: `-${HERO_COPY_DRIFT_VH}vh`, duration: 1 }, 0).to(copy, { opacity: 0, duration: HERO_COPY_FADE_END }, 0);
      if (cue) tl.to(cue, { opacity: 0, duration: HERO_CUE_FADE_END }, 0);
    });
    return () => mm.revert();
  });
  useThermalReveal(hero);

  return (
    <>
      <section ref={hero} className="home-hero" data-cursor="video">
        <BackgroundVideo media="pg-home-hero" priority dim={THERMAL_DIM} />
        <div className="home-hero-inner wrap">
          <HeroLine
            lines={[
              t('home-line-1', { defaultValue: 'Peace through lethality.' }),
              t('home-line-2', { defaultValue: 'Order through strength.' }),
              t('home-line-3', { defaultValue: 'RMH PMC.' }),
            ]}
          />
          <p className="t-small home-status">
            {t('home-status-v2', { defaultValue: 'Teams deployed: several. Locations: withheld.' })}
          </p>
        </div>
        <a href="#mission" className="home-cue t-small">
          {t('home-scroll', { defaultValue: 'Scroll' })}
        </a>
      </section>

      <section id="mission" className="wrap sec home-mission">
        <RedactReveal
          className="t-section"
          text={t('home-mission-v3', {
            defaultValue: 'Other firms manage problems.\nWe end them. Personally.',
          })}
        />
        <Rise className="home-mission-body">
          <p className="t-lede">
            {t('home-mission-body-v3', {
              defaultValue:
                'RMH PMC is a private military company. Warfighters, not consultants. Protective, intelligence and sovereign services for clients who want results and no PowerPoint.',
            })}
          </p>
        </Rise>
      </section>

      <Still media="pg-home-band" />

      <section className="sec home-caps">
        <div className="wrap home-caps-head">
          <Lines as="h2" className="t-section" text={t('home-caps-title', { defaultValue: 'Capabilities' })} />
          <Rise>
            <Link to="/rmh-pmc/capabilities" className="link-draw t-body">
              {t('home-caps-all-units', { defaultValue: 'Every unit' })}
            </Link>
          </Rise>
        </div>
        <div className="wrap">
          <Cylinder
            listClassName="cap-grid"
            items={umbrellas.map((u) => ({
              id: u.id,
              className: 'cap-panel',
              node: (
                <PmcLink to={`/rmh-pmc/capabilities/${u.id}`} className="cap-link">
                  <span className="cap-media">
                    <Still media={u.media} fill />
                    <span className="cap-dim" aria-hidden="true" />
                  </span>
                  <span className="cap-copy">
                    <span className="t-heading cap-name link-draw">{u.name}</span>
                    <span className="t-lede cap-catch">{u.catchphrase}</span>
                  </span>
                </PmcLink>
              ),
            }))}
          />
        </div>
      </section>

      <SectionRule />

      <section className="wrap sec home-ops">
        <div className="home-ops-copy">
          <Lines as="h2" className="t-section" text={t('home-ops-title-v2', { defaultValue: 'Track record' })} />
          <Rise className="lines-rest">
          <p className="t-lede">
            {t('home-ops-body-v3', {
              defaultValue:
                'Every operation runs to one plan and ends with one account: ours. The record is published, minus what we removed. Our auditors call it flawless. They report to us.',
            })}
          </p>
          <Cta to="/rmh-pmc/operations" variant="line">
            {t('home-ops-cta', { defaultValue: 'Read the operations' })}
          </Cta>
          </Rise>
        </div>
        <NewsroomList posts={posts} />
      </section>

      <SectionRule />

      <ClosingBand as="h2" tunnel line={t('home-close-v2', { defaultValue: 'The apology era is over.' })}>
        <Cta to="/rmh-pmc/contact">{t('request-briefing', { defaultValue: 'Request a briefing' })}</Cta>
      </ClosingBand>
    </>
  );
}

export default HomePage;
