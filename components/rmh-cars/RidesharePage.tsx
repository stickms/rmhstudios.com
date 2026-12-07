/**
 * The rideshare, explained: the seven classes, how a trip goes from request to
 * tip, the fare estimator, and the way in for drivers. Successor of the old
 * `/rideshare` landing page.
 */
import { useTranslation } from 'react-i18next';
import { useMewsMotion } from './motion/useMewsMotion';
import { CarsLink, ClosingBand, Cta, PageHero, SectionHead } from './shared';
import { CoachSilhouette } from './CoachSilhouette';
import { FareEstimator } from './FareEstimator';
import { useModels } from './models';

export function RidesharePage() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const ref = useMewsMotion<HTMLDivElement>();
  const steps = [
    {
      title: t('ride-step-map-title', { defaultValue: 'Map the trip' }),
      body: t('ride-step-map-body', {
        defaultValue: 'Search OpenStreetMap for a pickup and a drop-off, use your current location, or pick a saved place. The route and its road distance appear on the map.',
      }),
    },
    {
      title: t('ride-step-class-title', { defaultValue: 'Choose a class' }),
      body: t('ride-step-class-body', {
        defaultValue: 'Each of the seven classes shows its fare for this route before you book. Leave a note for the driver, or schedule the ride from five minutes to thirty days ahead.',
      }),
    },
    {
      title: t('ride-step-match-title', { defaultValue: 'A driver claims it' }),
      body: t('ride-step-match-body', {
        defaultValue: 'Approved drivers who are online see open requests and accept one. From then on you see their car, their plate and their position on the map, updated as they drive.',
      }),
    },
    {
      title: t('ride-step-tip-title', { defaultValue: 'Ride, rate, tip' }),
      body: t('ride-step-tip-body', {
        defaultValue: 'The fare is charged after the trip. Rate each other out of five, and add a tip if it was earned: every cent of it goes to the driver.',
      }),
    },
  ];

  return (
    <div ref={ref} className="rmhc-page">
      <PageHero
        kicker={t('rideshare-kicker', { defaultValue: 'Rideshare' })}
        title={t('rideshare-title', { defaultValue: 'The hire coach' })}
        line={t('rideshare-line', {
          defaultValue: 'A ride from any member of the community who drives for the Mews, priced before you book and tracked on the map until you arrive.',
        })}
      >
        <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
        <Cta to="/rmh-cars/drive" variant="line">
          {t('cta-drive', { defaultValue: 'Drive with us' })}
        </Cta>
      </PageHero>

      <section className="rmhc-sec">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('rideshare-classes-kicker', { defaultValue: 'Seven classes' })}
            title={t('rideshare-classes-title', { defaultValue: 'A carriage for every trip' })}
          />
          <ul className="rmhc-classlist">
            {models.map((m) => (
              <li key={m.slug} data-rise="">
                <CarsLink to={`/rmh-cars/models/${m.slug}`} className="rmhc-classrow">
                  <CoachSilhouette spec={m.body} frame="body" className="rmhc-classrow-svg" />
                  <span className="rmhc-classrow-text">
                    <span className="rmhc-heading">{m.info.name}</span>
                    <span className="rmhc-tagline">{m.copy.tagline}</span>
                    <span>{m.copy.blurb}</span>
                  </span>
                  <span className="rmhc-classrow-facts">
                    <span>{t('fact-seats', { defaultValue: '{{count}} seats', count: m.info.seats })}</span>
                    <span>{t('fact-eta', { defaultValue: '{{min}}–{{max}} min', min: m.info.etaMinutes[0], max: m.info.etaMinutes[1] })}</span>
                    <span>{t('fact-multiplier', { defaultValue: '×{{n}}', n: m.info.fareMultiplier })}</span>
                  </span>
                </CarsLink>
              </li>
            ))}
          </ul>
        </div>
      </section>

      <section className="rmhc-sec rmhc-sec-dark rmhc-roll">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('rideshare-how-kicker', { defaultValue: 'From request to tip' })}
            title={t('rideshare-how-title', { defaultValue: 'How a trip runs' })}
          />
          <ol className="rmhc-steps">
            {steps.map((s, i) => (
              <li key={i} data-rise="">
                <span className="rmhc-step-num" aria-hidden="true">
                  {['I', 'II', 'III', 'IV'][i]}
                </span>
                <h3 className="rmhc-heading">{s.title}</h3>
                <p>{s.body}</p>
              </li>
            ))}
          </ol>
        </div>
      </section>

      <section className="rmhc-sec">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('rideshare-estimate-kicker', { defaultValue: 'Before you book' })}
            title={t('rideshare-estimate-title', { defaultValue: 'Estimate any trip' })}
            lede={t('rideshare-estimate-lede', {
              defaultValue: 'Drag the distance and choose a class. The ride page prices your real route the same way, from its road distance and time.',
            })}
          />
          <FareEstimator />
        </div>
      </section>

      <ClosingBand
        line={t('rideshare-closing', { defaultValue: 'Drive for the Mews.' })}
        body={t('rideshare-closing-body', {
          defaultValue: 'Tell us about your car and your licence number. Once a reviewer approves you, go online and accept trips; you keep the fare less 20% and the insurance share, and every tip.',
        })}
      >
        <Cta to="/rmh-cars/drive">{t('rideshare-apply', { defaultValue: 'Start your application' })}</Cta>
        <Cta to="/rmh-cars/ownership" variant="line">
          {t('rideshare-requirements', { defaultValue: 'What your car needs' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
