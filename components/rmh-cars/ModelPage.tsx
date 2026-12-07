/**
 * One body of the Mews: the door panel, the turntable, the coachbuilder's
 * draught (pinned, dimensions drawn in), the specification and three sample
 * fares from the live tariff, the carriage it descends from, and the doors to
 * its neighbours in the showroom.
 */
import { useTranslation } from 'react-i18next';
import { fareBreakdown, formatUsd } from '@/lib/rideshare/geo';
import { MODEL_SLUGS, type ModelSlug } from '@/lib/rmh-cars/site';
import { formatMetres } from '@/lib/rmh-cars/specs';
import { useMewsMotion } from './motion/useMewsMotion';
import { Draught } from './motion/Draught';
import { CarsLink, ClosingBand, Cta, PageHero, SectionHead } from './shared';
import { FrameOrnament } from './ornament';
import { Turntable } from './Turntable';
import { useModels } from './models';
import { SAMPLE_TRIPS, tripLabel } from './trips';
import { ArchReveal, CrestFlip } from './fx/effects';

export function ModelPage({ slug }: { slug: ModelSlug }) {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const m = models.find((x) => x.slug === slug)!;
  const i = MODEL_SLUGS.indexOf(slug);
  const prev = models[(i + models.length - 1) % models.length]!;
  const next = models[(i + 1) % models.length]!;
  const ref = useMewsMotion<HTMLDivElement>([slug]);

  return (
    <div ref={ref} className="rmhc-page">
      <PageHero kicker={m.copy.epithet} title={m.info.name} line={`${m.copy.tagline}. ${m.copy.blurb}`}>
        <Cta to="/rmh-cars/ride">{t('model-book', { defaultValue: 'Book {{name}}', name: m.info.name })}</Cta>
        <Cta to="/rmh-cars/models" variant="line">
          {t('model-back', { defaultValue: 'Back to the showroom' })}
        </Cta>
      </PageHero>

      <section className="rmhc-sec">
        <div className="rmhc-wrap">
          <Turntable model={m} />
        </div>
      </section>

      <ArchReveal model={m} />

      <Draught
        spec={m.body}
        dims={m.dims}
        title={t('model-draught-title', { defaultValue: 'Side elevation of {{name}}, in metres', name: m.info.name })}
        rows={[
          { id: 'length', label: t('dim-length', { defaultValue: 'Length' }) },
          { id: 'height', label: slug === 'heli' ? t('dim-height-mast', { defaultValue: 'Height to the rotor hub' }) : t('dim-height', { defaultValue: 'Height' }) },
          { id: 'wheelbase', label: slug === 'heli' ? t('dim-skids', { defaultValue: 'Skid spacing' }) : t('dim-wheelbase', { defaultValue: 'Wheelbase' }) },
        ]}
        aside={
          <dl className="rmhc-specs">
            <div>
              <dt>{t('dim-width', { defaultValue: 'Width' })}</dt>
              <dd>{formatMetres(m.dims.width)}</dd>
            </div>
            {m.dims.rotor ? null : (
              <div>
                <dt>{t('dim-wheel', { defaultValue: 'Wheel diameter' })}</dt>
                <dd>{formatMetres(m.dims.wheel)}</dd>
              </div>
            )}
            {m.dims.rotor ? (
              <div>
                <dt>{t('dim-rotor', { defaultValue: 'Rotor diameter' })}</dt>
                <dd>{formatMetres(m.dims.rotor)}</dd>
              </div>
            ) : null}
            <div>
              <dt>{t('spec-seats', { defaultValue: 'Seats' })}</dt>
              <dd>{m.info.seats}</dd>
            </div>
            <div>
              <dt>{t('spec-pickup', { defaultValue: 'Typical pickup' })}</dt>
              <dd>{t('fact-eta', { defaultValue: '{{min}}–{{max}} min', min: m.info.etaMinutes[0], max: m.info.etaMinutes[1] })}</dd>
            </div>
            <div>
              <dt>{t('spec-multiplier', { defaultValue: 'Fare multiplier' })}</dt>
              <dd>{t('fact-multiplier', { defaultValue: '×{{n}}', n: m.info.fareMultiplier })}</dd>
            </div>
            <div>
              <dt>{t('spec-drivetrain', { defaultValue: 'Drivetrain' })}</dt>
              <dd>{m.copy.drivetrain}</dd>
            </div>
            <div>
              <dt>{t('spec-livery', { defaultValue: 'Livery' })}</dt>
              <dd>{m.copy.livery}</dd>
            </div>
          </dl>
        }
      />

      <CrestFlip model={m} />

      <section className="rmhc-sec rmhc-sec-dark">
        <div className="rmhc-wrap rmhc-split">
          <SectionHead
            kicker={t('model-fares-kicker', { defaultValue: 'What it costs' })}
            title={t('model-fares-title', { defaultValue: 'Three trips on the tariff' })}
            lede={t('model-fares-lede', {
              defaultValue: 'Worked with the same sum the ride page uses, before any tip. Your fare is shown before you book.',
            })}
          />
          <table className="rmhc-table" data-rise="">
            <caption className="rmhc-caption">{t('model-fares-caption', { defaultValue: '{{name}} fares for three reference trips', name: m.info.name })}</caption>
            <thead>
              <tr>
                <th scope="col">{t('col-trip', { defaultValue: 'Trip' })}</th>
                <th scope="col">{t('col-fare', { defaultValue: 'Fare' })}</th>
              </tr>
            </thead>
            <tbody>
              {SAMPLE_TRIPS.map((trip) => (
                <tr key={trip.id}>
                  <th scope="row">{tripLabel(t, trip.id)}</th>
                  <td>{formatUsd(fareBreakdown(trip.meters, trip.seconds, m.info.id).totalCents)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      <section className="rmhc-sec">
        <div className="rmhc-wrap">
          <article className="rmhc-frame rmhc-ancestry" data-rise="">
            <FrameOrnament crown />
            <p className="rmhc-kicker">{t('model-ancestry-kicker', { defaultValue: 'Descended from' })}</p>
            <h2 className="rmhc-title">{m.copy.ancestor}</h2>
            <p className="rmhc-illum">{m.copy.ancestry}</p>
          </article>
        </div>
      </section>

      <nav className="rmhc-sec rmhc-neighbours" aria-label={t('model-neighbours', { defaultValue: 'More of the showroom' })}>
        <div className="rmhc-wrap rmhc-pair">
          <CarsLink to={`/rmh-cars/models/${prev.slug}`} className="rmhc-neighbour" rel="prev">
            <span className="rmhc-kicker">{t('model-prev', { defaultValue: 'Previous door' })}</span>
            <span className="rmhc-heading">{prev.info.name}</span>
            <span>{prev.copy.epithet}</span>
          </CarsLink>
          <CarsLink to={`/rmh-cars/models/${next.slug}`} className="rmhc-neighbour rmhc-neighbour-next" rel="next">
            <span className="rmhc-kicker">{t('model-next', { defaultValue: 'Next door' })}</span>
            <span className="rmhc-heading">{next.info.name}</span>
            <span>{next.copy.epithet}</span>
          </CarsLink>
        </div>
      </nav>

      <ClosingBand line={t('model-closing', { defaultValue: '{{name}} is in the yard.', name: m.info.name })}>
        <Cta to="/rmh-cars/ride">{t('model-book', { defaultValue: 'Book {{name}}', name: m.info.name })}</Cta>
        <Cta to="/rmh-cars/drive" variant="line">
          {t('model-drive', { defaultValue: 'Drive {{name}}', name: m.info.name })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
