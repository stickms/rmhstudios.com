import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageFrame } from '@/components/feed/PageLayout';
import { SERVICES, type ServiceId } from './identities';
import { Motif } from './motifs';

/**
 * /services: a page from a printed trade directory. Every service is a listing under the verb a person would look it
 * up by, and each has bought a display ad set in its own type and colours (hubs.css). Printed, so still: states only.
 * No script: the page stays a static document.
 */
export function ServicesPage() {
  const { t } = useTranslation(['site', 'feed']);

  // Spelled out per id: i18next-cli cannot see through a computed key.
  const copy: Record<ServiceId, { verb: string; desc: string }> = {
    homes: {
      verb: t('services-verb-homes', { defaultValue: 'Find a home' }),
      desc: t('services-homes-desc', {
        defaultValue:
          'A housing marketplace that blends member-posted rentals and houses with real listings aggregated from across the web — browse them all on an interactive map.',
      }),
    },
    rmhladder: {
      verb: t('services-verb-ladder', { defaultValue: 'Find an early-career job' }),
      desc: t('services-ladder-desc', {
        defaultValue:
          'Discover verified internships, new-grad programs, and early-career roles pulled straight from official company job boards.',
      }),
    },
    rideshare: {
      verb: t('services-verb-rideshare', { defaultValue: 'Get a ride, or drive one' }),
      desc: t('services-rideshare-desc', {
        defaultValue:
          'Request a ride or sign up to drive with RMH Rideshare — map your trip and choose the ride class that fits.',
      }),
    },
    restaurant: {
      verb: t('services-verb-restaurant', { defaultValue: 'Book a table' }),
      desc: t('services-restaurant-desc', {
        defaultValue:
          'A molecular-gastronomy restaurant in a decommissioned Göteborg rebar foundry — nine spherified courses, read off a glass globe you turn with a finger.',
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
      desc: t('services-cars-desc', {
        defaultValue: 'The fleet behind RMH Rideshare — every model, in 3D, turnable.',
      }),
    },
    fashion: {
      verb: t('services-verb-fashion', { defaultValue: 'Dress a figure' }),
      desc: t('services-fashion-desc', {
        defaultValue: 'A 3D wardrobe built around a figure you design.',
      }),
    },
  };

  return (
    <PageFrame wide>
      <div className="hs" data-hub="services">
        <div className="hs-page">
          <header className="hs-head">
            <p className="hs-running">
              <span>{t('services-running-head', { defaultValue: 'Directory of services' })}</span>
              <span className="hs-running__leader" aria-hidden="true" />
              <span>{t('services-count', { defaultValue: '{{n}} listings', n: SERVICES.length })}</span>
            </p>
            <h1 className="hs-title">{t('nav-services', { ns: 'feed', defaultValue: 'Services' })}</h1>
            <p className="hs-lede">
              {t('services-subtitle-directory', {
                defaultValue: 'Listed by what you would look them up for. Every listing is its own place.',
              })}
            </p>
          </header>
          <ol className="hs-entries">
            {SERVICES.map((s) => (
              <li key={s.id} id={s.id} className="hs-entry">
                <div className="hs-text">
                  <h2 className="hs-verb">
                    <Link
                      to={s.href}
                      className="hs-link"
                      aria-labelledby={`hs-v-${s.id} hs-n-${s.id}`}
                      aria-describedby={`hs-d-${s.id}`}
                    >
                      <span id={`hs-v-${s.id}`}>{copy[s.id].verb}</span>
                    </Link>
                  </h2>
                  <p className="hs-listing">
                    <span id={`hs-n-${s.id}`} className="hs-listing__name" data-chip={s.chip}>
                      {s.id === 'restaurant' ? (
                        <>
                          Rebar <span className="hs-amp">&amp;</span> Rutabaga
                        </>
                      ) : (
                        s.name
                      )}
                    </span>
                    <span className="hs-leader" aria-hidden="true" />
                    <span className="hs-path" dir="ltr">{s.href}</span>
                  </p>
                  <p id={`hs-d-${s.id}`} className="hs-desc">
                    {copy[s.id].desc}
                  </p>
                </div>
                <div className="hs-ad" data-chip={s.chip} aria-hidden="true">
                  <div className="hs-ad__art">
                    <Motif id={s.id} />
                  </div>
                  <p className="hs-ad__name">
                    <span>
                      {s.id === 'restaurant' ? (
                        <>
                          Rebar <span className="hs-amp">&amp;</span> Rutabaga
                        </>
                      ) : (
                        s.name
                      )}
                    </span>
                    <span className="hs-arrow">→</span>
                  </p>
                </div>
              </li>
            ))}
          </ol>
        </div>
        <nav className="hs-thumbs" aria-label={t('services-thumbs', { defaultValue: 'Jump to a listing' })}>
          <ol>
            {SERVICES.map((s, i) => (
              <li key={s.id}>
                <a href={`#${s.id}`} aria-label={copy[s.id].verb}>
                  {i + 1}
                </a>
              </li>
            ))}
          </ol>
        </nav>
      </div>
    </PageFrame>
  );
}
