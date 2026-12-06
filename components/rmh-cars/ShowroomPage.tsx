/**
 * The showroom: the turntable with a picker of seven coach doors, the bays (one
 * door panel per body, each opening onto its model page) and the line-up at one
 * scale.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useMewsMotion } from './motion/useMewsMotion';
import { CarsLink, ClosingBand, Cta, PageHero, SectionHead } from './shared';
import { FrameOrnament } from './ornament';
import { CoachSilhouette } from './CoachSilhouette';
import { Turntable } from './Turntable';
import { useModels } from './models';
import type { ModelSlug } from '@/lib/rmh-cars/site';
import { formatMetres } from '@/lib/rmh-cars/specs';
import { BodyDust, BrassForge, WheelCylinder } from './fx/effects';

export function ShowroomPage() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const [selected, setSelected] = useState<ModelSlug>('x');
  const active = models.find((m) => m.slug === selected) ?? models[0]!;
  const ref = useMewsMotion<HTMLDivElement>();

  return (
    <div ref={ref} className="rmhc-page">
      <PageHero
        kicker={t('showroom-kicker', { defaultValue: 'The showroom' })}
        title={t('showroom-title', { defaultValue: 'Seven bodies, one hull' })}
        line={t('showroom-line', {
          defaultValue:
            'Every vehicle the rideshare dispatches is drawn from the same few cross-sections down its centreline. Turn one on the turntable, then open its door for the full draught.',
        })}
      />

      <section className="rmhc-sec">
        <div className="rmhc-wrap rmhc-stage-grid">
          <div className="rmhc-stage-main">
            <Turntable model={active} />
          </div>
          <div className="rmhc-stage-side">
            <h2 className="rmhc-heading" id="rmhc-picker-label">
              {t('showroom-picker', { defaultValue: 'On the turntable' })}
            </h2>
            <div role="radiogroup" aria-labelledby="rmhc-picker-label" className="rmhc-picker">
              {models.map((m) => (
                <button
                  key={m.slug}
                  type="button"
                  role="radio"
                  aria-checked={m.slug === selected}
                  className="rmhc-picker-door"
                  onClick={() => setSelected(m.slug)}
                >
                  <CoachSilhouette spec={m.body} frame="body" className="rmhc-picker-svg" />
                  <span className="rmhc-picker-name">{m.info.name}</span>
                  <span className="rmhc-picker-epithet">{m.copy.epithet}</span>
                </button>
              ))}
            </div>
            <div className="rmhc-stage-copy" aria-live="polite">
              <p className="rmhc-heading">{active.info.name}</p>
              <p className="rmhc-tagline">{active.copy.tagline}</p>
              <p>{active.copy.blurb}</p>
              <Cta to={`/rmh-cars/models/${active.slug}`} variant="line">
                {t('showroom-open', { defaultValue: 'Open the {{name}} door', name: active.info.name })}
              </Cta>
            </div>
          </div>
        </div>
      </section>

      <WheelCylinder />

      <BodyDust />

      <section className="rmhc-sec rmhc-sec-dark rmhc-roll">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('showroom-bays-kicker', { defaultValue: 'The bays' })}
            title={t('showroom-bays-title', { defaultValue: 'One door for every class' })}
            lede={t('showroom-bays-lede', {
              defaultValue: 'Seats, the usual wait for a pickup and the fare multiplier are the rideshare’s own figures for each class.',
            })}
          />
          <ul className="rmhc-bays">
            {models.map((m) => (
              <li key={m.slug} data-rise="">
                <CarsLink to={`/rmh-cars/models/${m.slug}`} className="rmhc-frame rmhc-bay">
                  <FrameOrnament />
                  <CoachSilhouette spec={m.body} frame="body" className="rmhc-bay-svg" />
                  <span className="rmhc-bay-name">{m.info.name}</span>
                  <span className="rmhc-bay-epithet">{m.copy.epithet}</span>
                  <span className="rmhc-bay-tagline">{m.copy.tagline}</span>
                  <span className="rmhc-bay-facts">
                    <span>{t('fact-seats', { defaultValue: '{{count}} seats', count: m.info.seats })}</span>
                    <span>
                      {t('fact-eta', { defaultValue: '{{min}}–{{max}} min', min: m.info.etaMinutes[0], max: m.info.etaMinutes[1] })}
                    </span>
                    <span>{t('fact-multiplier', { defaultValue: '×{{n}}', n: m.info.fareMultiplier })}</span>
                  </span>
                </CarsLink>
              </li>
            ))}
          </ul>
        </div>
      </section>

      <section className="rmhc-sec">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('showroom-lineup-kicker', { defaultValue: 'To scale' })}
            title={t('showroom-lineup-title', { defaultValue: 'The family, side by side' })}
            lede={t('showroom-lineup-lede', {
              defaultValue: 'One box for all seven, in metres. The shortest body is {{short}} long and the longest {{long}}.',
              short: formatMetres(Math.min(...models.map((m) => m.dims.length))),
              long: formatMetres(Math.max(...models.map((m) => m.dims.length))),
            })}
          />
          <ul className="rmhc-lineup">
            {models.map((m) => (
              <li key={m.slug} data-rise="">
                <CoachSilhouette spec={m.body} frame="fleet" draw className="rmhc-lineup-svg" />
                <span>{m.info.name}</span>
              </li>
            ))}
          </ul>
        </div>
      </section>

      <BrassForge />

      <ClosingBand
        line={t('showroom-closing', { defaultValue: 'Seen enough coachwork? Ride in it.' })}
        body={t('showroom-closing-body', { defaultValue: 'Every class in the showroom can be booked from the ride page.' })}
      >
        <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
        <Cta to="/rmh-cars/fares" variant="line">
          {t('home-tariff-cta', { defaultValue: 'Read the tariff' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
