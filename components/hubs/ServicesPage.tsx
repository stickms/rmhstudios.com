import { useEffect, useRef } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { SERVICES, type ServiceId } from './identities';
import { Thing } from './things';
import { WordmarkSprite } from './Wordmark';

/**
 * Without a pointer there is no hover, so a thing does its trick when it is scrolled to the reading height: the band
 * from a quarter to half of the way down the screen, about one entry tall.
 */
function useScrolledTo(list: React.RefObject<HTMLElement | null>) {
  useEffect(() => {
    if (!window.matchMedia('(hover: none)').matches) return;
    const seen = new IntersectionObserver(
      (entries) => {
        for (const e of entries) e.target.parentElement!.toggleAttribute('data-live', e.isIntersecting);
      },
      { rootMargin: '-25% 0px -50% 0px' },
    );
    list.current!.querySelectorAll('.hs-thing').forEach((el) => seen.observe(el));
    return () => seen.disconnect();
  }, [list]);
}

/**
 * /services: a table of eight small things. Each service is something you could pick up (a pop-up street, a time card, a
 * matchbook, a banknote; things.tsx), over the verb a person would look it up by and one line about it. The whole entry
 * is one link (`.hub-link`, hubs.css). Under the pointer, the keyboard's focus or a finger's scroll a thing does its
 * trick: all of it is CSS transitions on transform and opacity (services.css), so it can be cut short at any moment and
 * goes back the way it came.
 */
export function ServicesPage() {
  const { t } = useTranslation(['site', 'feed']);
  const table = useRef<HTMLOListElement>(null);
  useScrolledTo(table);

  // Spelled out per id: i18next-cli cannot see through a computed key.
  const copy: Record<ServiceId, { verb: string; desc: string }> = {
    homes: {
      verb: t('services-verb-homes', { defaultValue: 'Find a home' }),
      desc: t('services-homes-desc-v2', {
        defaultValue:
          'A housing marketplace of member-posted rentals and houses, with real listings gathered from across the web, all on one map.',
      }),
    },
    rmhladder: {
      // A non-breaking hyphen (U+2011): the line never breaks inside "early-career".
      verb: t('services-verb-ladder-v2', { defaultValue: 'Find an early‑career job' }),
      desc: t('services-ladder-desc', {
        defaultValue:
          'Discover verified internships, new-grad programs, and early-career roles pulled straight from official company job boards.',
      }),
    },
    rideshare: {
      verb: t('services-verb-rideshare', { defaultValue: 'Get a ride, or drive one' }),
      desc: t('services-rideshare-desc-v2', {
        defaultValue:
          'Request a ride or sign up to drive with RMH Rideshare. Map your trip and choose the ride class that fits.',
      }),
    },
    restaurant: {
      verb: t('services-verb-restaurant', { defaultValue: 'Book a table' }),
      desc: t('services-restaurant-desc-v2', {
        defaultValue:
          'A molecular-gastronomy restaurant in a decommissioned Göteborg rebar foundry. Nine spherified courses, read off a glass globe you turn with a finger.',
      }),
    },
    medschools: {
      verb: t('services-verb-medschools', { defaultValue: 'Check a med school' }),
      desc: t('services-medschools-desc', {
        ns: 'feed',
        defaultValue:
          'Med school application cycles by school: reported interview invites and decisions, past cycles and interview questions.',
      }),
    },
    cars: {
      verb: t('services-verb-cars', { defaultValue: 'Look at a car' }),
      desc: t('services-cars-desc-v2', {
        defaultValue: 'The fleet behind RMH Rideshare. Every model in 3D, to turn and look over.',
      }),
    },
    fashion: {
      verb: t('services-verb-fashion', { defaultValue: 'Dress a figure' }),
      desc: t('services-fashion-desc', {
        defaultValue: 'A 3D wardrobe built around a figure you design.',
      }),
    },
    rmexchange: {
      verb: t('services-verb-rmexchange', { defaultValue: 'Trade with play money' }),
      desc: t('services-rmexchange-desc', {
        defaultValue:
          'A simulated stock and crypto exchange. Twenty parody stocks and three RMH coins trade on a live order book, from the screen or from code.',
      }),
    },
  };

  return (
    <PageLayout wide title={t('nav-services', { ns: 'feed', defaultValue: 'Services' })}>
      <div className="hs" data-hub="services">
        <WordmarkSprite chips={SERVICES.map((s) => s.chip)} />
        <ol className="hs-table" ref={table}>
          {SERVICES.map((s) => (
            <li key={s.id} id={s.id} className="hs-item">
              <div className="hs-thing" data-chip={s.chip} aria-hidden="true">
                <Thing id={s.id} />
              </div>
              <div className="hs-text">
                <h2 className="hs-verb">
                  <Link
                    to={s.href}
                    className="hub-link"
                    aria-labelledby={`hs-v-${s.id} hs-n-${s.id}`}
                    aria-describedby={`hs-d-${s.id}`}
                  >
                    <bdi id={`hs-v-${s.id}`}>{copy[s.id].verb}</bdi>
                    <span className="hs-arrow" aria-hidden="true">
                      →
                    </span>
                    <span id={`hs-n-${s.id}`} className="hub-vh">
                      {s.name}
                    </span>
                  </Link>
                </h2>
                <p id={`hs-d-${s.id}`} className="hs-desc">
                  <bdi>{copy[s.id].desc}</bdi>
                </p>
              </div>
            </li>
          ))}
        </ol>
      </div>
    </PageLayout>
  );
}
