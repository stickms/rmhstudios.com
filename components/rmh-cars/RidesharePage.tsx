/**
 * The rideshare, as the cab rank seen from above at night: seven painted bays under one lamp-line, each bay's
 * markings carrying its class's live fare for the trip distance on the kerb meter (`fareBreakdown`, the same sum
 * the ride page uses). Choosing a bay pulls its car forward and lays out the sample trips for that class. The four
 * steps of a trip are the road signs after the rank.
 *
 * The bays are a native radio group, so arrows and Tab work and the choice is announced; nothing here loops.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Slider } from '@/components/ui/slider';
import { fareBreakdown, formatUsd } from '@/lib/rideshare/geo';
import { CarsLink, Cta } from './shared';
import { Plan } from './Plan';
import { useModels } from './models';
import { SAMPLE_TRIPS, tripLabel } from './trips';

/** Average city speed the kerb meter assumes for the time component, km/h. */
export const RANK_KMH = 30;

export function RidesharePage() {
  const { t } = useTranslation('c-rmh-cars');
  const fmt = useLocaleFormat();
  const models = useModels();
  const [km, setKm] = useState(8);
  const [slug, setSlug] = useState(models[0]!.slug);
  const seconds = Math.round((km / RANK_KMH) * 3600);
  const chosen = models.find((m) => m.slug === slug)!;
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
    <div className="rmhc-pg rk-page" data-pg="rideshare">
      <section className="rk-rank" aria-labelledby="rk-title">
        <header className="rk-intro rmhc-head">
          <p className="rmhc-head-kicker">{t('rideshare-kicker', { defaultValue: 'Rideshare' })}</p>
          <h1 className="rmhc-head-title" id="rk-title">
            {t('rideshare-title', { defaultValue: 'The hire coach' })}
          </h1>
          <p className="rk-line">
            {t('rideshare-line', {
              defaultValue: 'A ride from any member of the community who drives for the Mews, priced before you book and tracked on the map until you arrive.',
            })}
          </p>
          <div className="rk-actions">
            <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
            <Cta to="/rmh-cars/drive" variant="line">
              {t('cta-drive', { defaultValue: 'Drive with us' })}
            </Cta>
          </div>
        </header>

        <div className="rk-meter rmhc-site-tokens">
          <label className="rk-meter-label" htmlFor="rk-km">
            {t('estimator-distance', { defaultValue: 'Trip distance' })}
          </label>
          <output className="rk-meter-km" htmlFor="rk-km">
            {t('estimator-km', { defaultValue: '{{km}} km', km: fmt.number(km) })}
          </output>
          <Slider id="rk-km" min={1} max={60} step={1} value={[km]} onValueChange={(v) => setKm(v[0] ?? km)} aria-label={t('estimator-distance', { defaultValue: 'Trip distance' })} />
          <p className="rk-note">{t('estimator-assumes', { defaultValue: 'Time is estimated at {{kmh}} km/h, a typical city average.', kmh: fmt.number(RANK_KMH) })}</p>
        </div>

        <fieldset className="rk-bays">
          <legend className="rk-sr">
            {t('rideshare-classes-title', { defaultValue: 'A carriage for every trip' })}
            {'. '}
            {t('rideshare-rank-lede', {
              defaultValue: 'Each bay is painted with its class’s fare for the trip on the meter. Pick a bay to bring its car to the kerb.',
            })}
          </legend>
          {models.map((m, i) => {
            const fare = fareBreakdown(km * 1000, seconds, m.info.id);
            return (
              <label key={m.slug} className="rk-bay" data-on={m.slug === slug ? 'yes' : 'no'} data-model={m.slug} style={{ ['--bay' as string]: i }}>
                {/* ui-handrolled-ok: a native radio group drawn as painted bays; the input is visually hidden. */}
                <input type="radio" name="rk-bay" value={m.slug} checked={m.slug === slug} onChange={() => setSlug(m.slug)} className="rk-radio" />
                <span className="rk-bay-box" aria-hidden="true">
                  <span className="rk-car">
                    <Plan spec={m.body} livery={m.slug} className="rk-plan" />
                  </span>
                </span>
                <span className="rk-bay-mark">
                  <span className="rk-bay-name">{m.info.name}</span>
                  <span className="rk-bay-fare">{formatUsd(fare.totalCents)}</span>
                  <span className="rk-bay-seats">
                    {t('fact-seat-count', { defaultValue_one: '{{n}} seat', defaultValue_other: '{{n}} seats', count: m.info.seats, n: fmt.number(m.info.seats) })}
                  </span>
                  <span className="rk-bay-pick" aria-hidden="true">
                    {m.slug === slug ? '▲' : ''}
                  </span>
                </span>
              </label>
            );
          })}
        </fieldset>
        <div className="rk-kerb" aria-hidden="true" />

        <div className="rk-detail" aria-live="polite">
          <div className="rk-detail-head">
            <h2 className="rk-h3">{chosen.info.name}</h2>
            <p className="rk-detail-tag">{chosen.copy.tagline}</p>
            <p className="rk-detail-blurb">{chosen.copy.blurb}</p>
            <p className="rk-detail-facts">
              {t('fact-eta', { defaultValue: '{{min}}–{{max}} min', min: fmt.number(chosen.info.etaMinutes[0]), max: fmt.number(chosen.info.etaMinutes[1]) })}
              {' · '}
              {t('fact-multiplier', { defaultValue: '×{{n}}', n: fmt.number(chosen.info.fareMultiplier) })}
            </p>
            <CarsLink to={`/rmh-cars/models/${chosen.slug}`} className="rk-more">
              {t('rideshare-see-model', { defaultValue: 'See the {{name}} in the showroom', name: chosen.info.name })}
            </CarsLink>
          </div>
          <ul className="rk-trips">
            {SAMPLE_TRIPS.map((trip) => {
              const f = fareBreakdown(trip.meters, trip.seconds, chosen.info.id);
              return (
                <li key={trip.id}>
                  <span className="rk-trip-label">{tripLabel(t, trip.id)}</span>
                  <span className="rk-trip-fare">{formatUsd(f.totalCents)}</span>
                </li>
              );
            })}
          </ul>
        </div>
      </section>

      <section className="rk-route" aria-labelledby="rk-how-h">
        <p className="rk-kicker">{t('rideshare-how-kicker', { defaultValue: 'From request to tip' })}</p>
        <h2 className="rk-h2" id="rk-how-h">
          {t('rideshare-how-title', { defaultValue: 'How a trip runs' })}
        </h2>
        <ol className="rk-road">
          <li className="rk-cab" aria-hidden="true">
            <Plan spec={models[0]!.body} livery={models[0]!.slug} className="rk-plan" />
          </li>
          {steps.map((s, i) => (
            <li key={i} className="rk-stop">
              <span className="rk-box" aria-hidden="true">
                {fmt.number(i + 1)}
              </span>
              <h3 className="rk-h3">{s.title}</h3>
              <p>{s.body}</p>
            </li>
          ))}
        </ol>
      </section>

      <footer className="rk-close">
        <p className="rk-close-line">{t('rideshare-closing', { defaultValue: 'Drive for the Mews.' })}</p>
        <p className="rk-close-body">
          {t('rideshare-closing-body', {
            defaultValue: 'Tell us about your car and your licence number. Once a reviewer approves you, go online and accept trips; you keep the fare less 20% and the insurance share, and every tip.',
          })}
        </p>
        <div className="rk-actions">
          <Cta to="/rmh-cars/drive">{t('rideshare-apply', { defaultValue: 'Start your application' })}</Cta>
          <Cta to="/rmh-cars/ownership" variant="line">
            {t('rideshare-requirements', { defaultValue: 'What your car needs' })}
          </Cta>
        </div>
      </footer>
    </div>
  );
}
