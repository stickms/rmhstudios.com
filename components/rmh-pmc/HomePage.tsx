/**
 * RMH PMC home: full-screen footage with the company line arriving word by
 * word, the mission under redaction bars, the five umbrellas on a rail, the
 * Los Sueños record in three numbers, the latest statements, and a closing band.
 *
 * Everything is in the server HTML; scripts only add the motion.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { PmcPostSummary } from '@/lib/rmh-pmc/newsroom';
import { useUmbrellas } from './capabilities';
import { Cta, SectionRule } from './shared';
import { BackgroundVideo } from './motion/BackgroundVideo';
import { Counter } from './motion/Counter';
import { Rail } from './motion/Rail';
import { RedactReveal } from './motion/RedactReveal';
import { Rise } from './motion/Rise';
import { Still } from './motion/Still';
import { useGsapScope } from './motion/useGsapScope';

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
    <h1 ref={ref} className="t-display hero-line" aria-label={lines.join(' ')}>
      {lines.map((line) => (
        <span className="hero-row" key={line} aria-hidden="true">
          {line.split(' ').map((word, i) => (
            <span className="hero-word" key={`${word}-${i}`}>
              {word}
            </span>
          ))}
        </span>
      ))}
    </h1>
  );
}

export function HomePage({ posts }: { posts: PmcPostSummary[] }) {
  const { t } = useTranslation('c-rmh-pmc');
  const umbrellas = useUmbrellas();

  return (
    <>
      <section className="home-hero" data-cursor="video">
        <BackgroundVideo media="hero" priority dim={0.5} />
        <div className="home-hero-inner wrap">
          <HeroLine
            lines={[
              t('home-line-1', { defaultValue: 'Peace through lethality.' }),
              t('home-line-2', { defaultValue: 'Order through strength.' }),
              t('home-line-3', { defaultValue: 'RMH PMC.' }),
            ]}
          />
          <p className="t-small home-status">
            <span className="live-dot" aria-hidden="true" />
            {t('home-status', { defaultValue: 'Los Sueños: curfew in force, 20:00–05:00' })}
          </p>
        </div>
        <a href="#mission" className="home-cue t-small">
          {t('home-scroll', { defaultValue: 'Scroll' })}
        </a>
      </section>

      <section id="mission" className="wrap sec home-mission">
        <RedactReveal
          className="t-section"
          text={t('home-mission', {
            defaultValue: 'We were asked to make a difficult situation quieter.\nWe made it silent.',
          })}
        />
        <Rise className="home-mission-body">
          <p className="t-lede">
            {t('home-mission-body', {
              defaultValue:
                'RMH PMC is a private military company. We deliver protective, intelligence and sovereign services to clients who prefer results to explanations. Our posture is excellent.',
            })}
          </p>
        </Rise>
      </section>

      <Still media="still-home" ratio="21 / 9" />

      <section className="sec home-caps">
        <div className="wrap home-caps-head">
          <Rise>
            <h2 className="t-section">{t('home-caps-title', { defaultValue: 'Capabilities' })}</h2>
          </Rise>
          <Rise>
            <Link to={'/rmh-pmc/capabilities' as '/rmh-pmc'} className="link-draw t-body">
              {t('home-caps-all', { defaultValue: 'All capabilities' })}
            </Link>
          </Rise>
        </div>
        <Rail
          items={umbrellas.map((u) => ({
            href: `/rmh-pmc/capabilities/${u.id}`,
            media: u.media,
            title: u.name,
            line: u.catchphrase,
          }))}
        />
      </section>

      <SectionRule />

      <section className="wrap sec home-ops">
        <Rise className="home-ops-copy">
          <h2 className="t-section">{t('home-ops-title', { defaultValue: 'Los Sueños' })}</h2>
          <p className="t-lede">
            {t('home-ops-body', {
              defaultValue:
                'Three operations across three nights. The city is quiet now. We would like that noted, and so would the curfew.',
            })}
          </p>
          <Cta to="/rmh-pmc/operations" variant="line">
            {t('home-ops-cta', { defaultValue: 'Read the operations' })}
          </Cta>
        </Rise>
        <dl className="home-stats">
          <div className="home-stat">
            <dt className="t-small">{t('home-stat-ops', { defaultValue: 'Operations' })}</dt>
            <dd className="t-section">
              <Counter value={3} />
            </dd>
          </div>
          <div className="home-stat">
            <dt className="t-small">{t('home-stat-nights', { defaultValue: 'Nights' })}</dt>
            <dd className="t-section">
              <Counter value={3} />
            </dd>
          </div>
          <div className="home-stat">
            <dt className="t-small">{t('home-stat-reduction', { defaultValue: 'Reduction' })}</dt>
            <dd className="t-section">
              <Counter value={100} suffix="%" />
            </dd>
          </div>
        </dl>
      </section>

      <SectionRule />

      <section className="wrap sec home-news">
        <Rise>
          <h2 className="t-section">{t('home-news-title', { defaultValue: 'Newsroom' })}</h2>
        </Rise>
        {posts.length === 0 ? (
          <p className="t-lede newsroom-empty">{t('newsroom-empty', { defaultValue: 'No statements cleared for release yet.' })}</p>
        ) : (
          <ol className="newsroom-list">
            {posts.map((post) => (
              <li key={post.slug} className="newsroom-row">
                <Rise>
                  <Link to={`/rmh-pmc/newsroom/${post.slug}` as '/rmh-pmc'} className="newsroom-link">
                    <time className="t-small newsroom-date" dateTime={post.date}>
                      {post.date}
                    </time>
                    <span className="newsroom-text">
                      <span className="t-heading newsroom-title link-draw">{post.title}</span>
                      {post.description ? <span className="t-body newsroom-desc">{post.description}</span> : null}
                    </span>
                  </Link>
                </Rise>
              </li>
            ))}
          </ol>
        )}
        <Link to={'/rmh-pmc/newsroom' as '/rmh-pmc'} className="link-draw t-body home-news-all">
          {t('home-news-all', { defaultValue: 'All statements' })}
        </Link>
      </section>

      <SectionRule />

      <section className="wrap sec home-close">
        <RedactReveal className="t-section" text={t('home-close', { defaultValue: 'Warriors, not apologies.' })} />
        <Rise>
          <Cta to="/rmh-pmc/contact">{t('home-close-cta', { defaultValue: 'Request a briefing' })}</Cta>
        </Rise>
      </section>
    </>
  );
}

export default HomePage;
