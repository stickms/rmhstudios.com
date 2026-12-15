import { Fragment } from 'react';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { HubPanel, HubPanelTrigger, hubAnchor } from './HubMenu';
import { SERVICES, type ServiceId } from './identities';
import { Motif } from './motifs';
import { morphAnchorStyle } from '@/components/ui/morph-menu';
import { Swatches, Wordmark, WordmarkSprite } from './Swatches';

/**
 * /services: a directory page on the site's own paper. Every service is a listing under the verb a person would look
 * it up by, with a display ad that is the destination's chip: its ground, ink, accent and wordmark (hubs.css), mounted
 * with one keyline. A thumb index jumps to each listing. No script: the page stays a static document.
 */
export function ServicesPage() {
  const { t } = useTranslation(['site', 'feed']);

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
    <PageLayout
      title={t('nav-services', { ns: 'feed', defaultValue: 'Services' })}
      description={t('services-subtitle-v3', {
        defaultValue:
          'Housing, jobs, rides, a restaurant, med school cycles, cars, clothes and a play-money exchange, each run by RMH Studios.',
      })}
    >
      <div className="hs" data-hub="services">
        <WordmarkSprite chips={SERVICES.map((s) => s.chip)} />
        {/* First in the document, so Tab reaches the index before the entries on a phone, where it sits on top. */}
        <nav className="hs-thumbs" aria-label={t('services-thumbs', { defaultValue: 'Jump to a listing' })}>
          <ol>
            {SERVICES.map((s, i) => (
              <li key={s.id}>
                <a href={`#${s.id}`}>
                  {i + 1}
                  <span className="hub-vh"> {copy[s.id].verb}</span>
                </a>
              </li>
            ))}
          </ol>
        </nav>
        <div className="hs-page">
          <p className="hs-run">
            <bdi>{t('services-directory', { defaultValue: 'Directory' })}</bdi>
            <span className="hs-leader" aria-hidden="true" />
            <bdi>{t('services-listings', { defaultValue: '{{count}} listings', count: SERVICES.length })}</bdi>
          </p>
          <ol className="hs-entries">
            {SERVICES.map((s) => (
              <Fragment key={s.id}>
                <li id={s.id} className="hs-entry" data-mp-host="" style={morphAnchorStyle(hubAnchor(s.chip))}>
                  <div className="hs-text">
                    <h2 className="hs-verb">
                      <HubPanelTrigger
                        chip={s.chip}
                        className="hs-link"
                        aria-labelledby={`hs-v-${s.id} hs-n-${s.id}`}
                        aria-describedby={`hs-d-${s.id}`}
                      >
                        <bdi id={`hs-v-${s.id}`}>{copy[s.id].verb}</bdi>
                      </HubPanelTrigger>
                    </h2>
                    <p className="hs-listing">
                      <span id={`hs-n-${s.id}`} className="hs-listing__name" data-chip={s.chip}>
                        <Wordmark chip={s.chip} name={s.name} />
                      </span>
                      <span className="hs-leader" aria-hidden="true" />
                      <span className="hs-path" dir="ltr">
                        {s.href}
                      </span>
                    </p>
                    <p id={`hs-d-${s.id}`} className="hs-desc">
                      <bdi>{copy[s.id].desc}</bdi>
                    </p>
                  </div>
                  <div className="hs-ad" data-chip={s.chip} aria-hidden="true">
                    <div className="hs-ad__art">
                      <Motif id={s.id} />
                    </div>
                    <div className="hs-ad__foot">
                      <p className="hs-ad__name">
                        <span>
                          <Wordmark chip={s.chip} name={s.name} />
                        </span>
                        <span className="hs-arrow">→</span>
                      </p>
                      <Swatches chip={s.chip} />
                    </div>
                  </div>
                  <HubPanel chip={s.chip} />
                </li>
              </Fragment>
            ))}
          </ol>
        </div>
      </div>
    </PageLayout>
  );
}
