import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Compass } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { HomeObject } from './HomeObject';
import './home-orbit.css';

/**
 * Home's hero (Orbit): the studio's own line, "RMH Studios Presents" (owner, 2026-12-14), and the way in, "Go
 * exploring", to Explore (owner, 2026-12-15). It is always this line: there is no release hero any more (owner,
 * 2026-12-15: releases, patch notes and site changes have their own announcements card). It needs no data, so Home
 * draws it at once, outside the streamed feed (HomeFeed.tsx).
 *
 * A plate on the card curve. On the inline-start side the words: the line, one face and one line, rising through a
 * mask; the lede (wide screens only); the action. On the inline-end side the OBJECT: a laptop on a plinth, in 3D once
 * the page is idle (HomeObject.tsx). The rise is CSS only and is off under Still and reduced motion (home-orbit.css).
 */
export function HomeHero() {
  const { t } = useTranslation('feed');
  return (
    <section className="home-hero" aria-labelledby="home-hero-presents" data-slot="home-hero">
      <div className="home-hero__words">
        <h1 id="home-hero-presents" className="home-hero__title home-hero__title--presents">
          <Link to="/explore" search={{ q: '', tab: 'top' }} className="home-hero__title-link">
            {/* One line in one face (owner, 2026-12-14): it runs out over the laptop rather than break. */}
            <span className="home-line">
              <span>
                {t('home-hero-presents-a', { defaultValue: 'RMH Studios' })}{' '}
                {t('home-hero-presents-b', { defaultValue: 'Presents' })}
              </span>
            </span>
          </Link>
        </h1>
        <p className="home-hero__lede">
          {t('home-hero-fallback-lede', {
            defaultValue: 'Games, news, communities and a store from RMH Studios, with the people who use them.',
          })}
        </p>
      </div>
      <HomeObject banner={null} />
      <div className="home-hero__actions">
        {/* The way in is Explore, as the line above it is (owner, 2026-12-15). */}
        <Button asChild variant="primary" className="home-btn">
          <Link to="/explore" search={{ q: '', tab: 'top' }}>
            <Compass aria-hidden />
            {t('home-hero-go-exploring', { defaultValue: 'Go exploring' })}
          </Link>
        </Button>
      </div>
    </section>
  );
}
