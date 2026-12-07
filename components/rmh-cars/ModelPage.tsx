/**
 * One body of the Mews as its own motor-show poster. The livery is the page: a flat field on the left holds the name
 * (Abril Fatface, stacked and fitted to the field), the maker's plate, the draught, the three-trip fares, the carriage
 * it descends from and the doors either side. The right pane is sticky: the 3D body stands over a ghost of its ancestor
 * and, as the page scrolls, the car replaces the carriage (a single scroll-driven variable, `--mp-p`).
 *
 * Everything is in the server HTML. Per-body differences are data: `POSTER_VARIANT`, not copies of the component.
 */
import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { fareBreakdown, formatUsd } from '@/lib/rideshare/geo';
import { MODEL_SLUGS, type ModelSlug } from '@/lib/rmh-cars/site';
import { formatMetres } from '@/lib/rmh-cars/specs';
import { CarsLink, Cta } from './shared';
import { Elevation } from './Elevation';
import { Turntable } from './Turntable';
import { useModels } from './models';
import { SAMPLE_TRIPS, tripLabel } from './trips';

/** How each body's poster differs: the layout flag the stylesheet reads from `data-variant`. */
export const POSTER_VARIANT: Record<ModelSlug, 'plain' | 'vertical' | 'narrow' | 'seats' | 'double'> = {
  x: 'plain',
  comfort: 'plain',
  black: 'double',
  green: 'plain',
  xl: 'seats',
  bike: 'narrow',
  heli: 'vertical',
};

const ANCESTOR: Record<ModelSlug, { src: string; w: number; h: number }> = {
  x: { src: '/images/rmh-cars/ancestor-x.jpg', w: 1200, h: 800 },
  comfort: { src: '/images/rmh-cars/ancestor-comfort.jpg', w: 1200, h: 800 },
  black: { src: '/images/rmh-cars/ancestor-black.jpg', w: 1200, h: 800 },
  green: { src: '/images/rmh-cars/ancestor-green.jpg', w: 1200, h: 800 },
  xl: { src: '/images/rmh-cars/ancestor-xl.jpg', w: 1200, h: 800 },
  bike: { src: '/images/rmh-cars/ancestor-bike.jpg', w: 1092, h: 1400 },
  heli: { src: '/images/rmh-cars/ancestor-heli.jpg', w: 880, h: 1100 },
};

/** "RMH-COMFORT" -> ["RMH", "COMFORT"]: the name is stacked at the hyphen. */
export function nameLines(name: string): string[] {
  return name.split('-').filter(Boolean);
}

/** Writes the scroll progress (0 to 1) to `--mp-p` on the page root; nothing runs under reduced motion. */
function useScrollProgress(ref: React.RefObject<HTMLElement | null>) {
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof window === 'undefined') return;
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    if (mq.matches) {
      el.style.setProperty('--mp-p', '1');
      return;
    }
    // A scroll event already arrives once a frame, so the handler writes the variable directly.
    const update = () => {
      const max = Math.max(1, el.scrollHeight - window.innerHeight);
      const p = Math.min(1, Math.max(0, window.scrollY / (max * 0.6)));
      el.style.setProperty('--mp-p', p.toFixed(3));
    };
    update();
    window.addEventListener('scroll', update, { passive: true });
    window.addEventListener('resize', update);
    return () => {
      window.removeEventListener('scroll', update);
      window.removeEventListener('resize', update);
    };
  }, [ref]);
}

export function ModelPage({ slug }: { slug: ModelSlug }) {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const m = models.find((x) => x.slug === slug)!;
  const i = MODEL_SLUGS.indexOf(slug);
  const prev = models[(i + models.length - 1) % models.length]!;
  const next = models[(i + 1) % models.length]!;
  const ref = useRef<HTMLDivElement>(null);
  useScrollProgress(ref);

  const variant = POSTER_VARIANT[slug];
  const lines = nameLines(m.info.name);
  const chars = Math.max(4, ...lines.map((l) => l.length));
  const photo = ANCESTOR[slug];
  const isHeli = Boolean(m.dims.rotor);

  return (
    <div
      ref={ref}
      className="rmhc-pg mp-page"
      data-pg="model"
      data-model={slug}
      data-variant={variant}
      style={{ '--mp-chars': chars, '--mp-p': 0 } as React.CSSProperties}
    >
      <div className="mp-split">
        <header className="mp-head">
          <p className="mp-kicker">{m.copy.epithet}</p>
          <h1 className="mp-name" aria-label={m.info.name}>
            {lines.map((l, n) => (
              <span key={n} className="mp-name-line" aria-hidden="true">
                {l}
              </span>
            ))}
          </h1>
          <p className="mp-tagline">{m.copy.tagline}</p>
          <p className="mp-blurb">{m.copy.blurb}</p>

          <div className="mp-plate" role="group" aria-label={t('mp-plate-label', { defaultValue: 'Maker’s plate' })}>
            <p className="mp-plate-maker">{t('mp-plate-maker', { defaultValue: 'RMH Cars · The Mews' })}</p>
            <p className="mp-plate-name">{m.info.name}</p>
            <dl className="mp-plate-grid">
              <div>
                <dt>{t('dim-length', { defaultValue: 'Length' })}</dt>
                <dd dir="ltr">{formatMetres(m.dims.length)}</dd>
              </div>
              <div>
                <dt>{t('spec-seats', { defaultValue: 'Seats' })}</dt>
                <dd>
                  {m.info.seats}
                  {variant === 'seats' ? (
                    <span className="mp-seatmarks" aria-hidden="true">
                      {Array.from({ length: m.info.seats }, (_, k) => (
                        <i key={k} />
                      ))}
                    </span>
                  ) : null}
                </dd>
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
          </div>

          <div className="mp-actions">
            <Cta to="/rmh-cars/ride">{t('model-book', { defaultValue: 'Book {{name}}', name: m.info.name })}</Cta>
            <Cta to="/rmh-cars/models" variant="line">
              {t('model-back', { defaultValue: 'Back to the showroom' })}
            </Cta>
          </div>
        </header>

        <aside className="mp-pane" aria-label={t('mp-pane-label', { defaultValue: '{{name}} on the turntable', name: m.info.name })}>
          <figure className="mp-ghost">
            <img src={photo.src} alt="" width={photo.w} height={photo.h} loading="lazy" decoding="async" className="mp-ghost-img" suppressHydrationWarning />
            <figcaption>{m.copy.ancestor}</figcaption>
          </figure>
          <Turntable model={m} className="mp-stage" />
        </aside>

        <div className="mp-body">
          <section className="mp-sec" aria-labelledby="mp-draught-h">
            <h2 className="mp-h2" id="mp-draught-h">
              {t('mp-draught-h', { defaultValue: 'The draught' })}
            </h2>
            <Elevation
              spec={m.body}
              frame="body"
              dims
              title={t('model-draught-title', { defaultValue: 'Side elevation of {{name}}, in metres', name: m.info.name })}
              className="mp-draught"
              strokeWidth={1.75}
            />
            <dl className="mp-specs">
              <div>
                <dt>{t('dim-length', { defaultValue: 'Length' })}</dt>
                <dd dir="ltr">{formatMetres(m.dims.length)}</dd>
              </div>
              <div>
                <dt>{t('dim-width', { defaultValue: 'Width' })}</dt>
                <dd dir="ltr">{formatMetres(m.dims.width)}</dd>
              </div>
              <div>
                <dt>{isHeli ? t('dim-height-mast', { defaultValue: 'Height to the rotor hub' }) : t('dim-height', { defaultValue: 'Height' })}</dt>
                <dd dir="ltr">{formatMetres(m.dims.height)}</dd>
              </div>
              <div>
                <dt>{isHeli ? t('dim-skids', { defaultValue: 'Skid spacing' }) : t('dim-wheelbase', { defaultValue: 'Wheelbase' })}</dt>
                <dd dir="ltr">{formatMetres(m.dims.wheelbase)}</dd>
              </div>
              {m.dims.rotor ? (
                <div>
                  <dt>{t('dim-rotor', { defaultValue: 'Rotor diameter' })}</dt>
                  <dd dir="ltr">{formatMetres(m.dims.rotor)}</dd>
                </div>
              ) : (
                <div>
                  <dt>{t('dim-wheel', { defaultValue: 'Wheel diameter' })}</dt>
                  <dd dir="ltr">{formatMetres(m.dims.wheel)}</dd>
                </div>
              )}
              <div>
                <dt>{t('spec-pickup', { defaultValue: 'Typical pickup' })}</dt>
                <dd>{t('fact-eta', { defaultValue: '{{min}}–{{max}} min', min: m.info.etaMinutes[0], max: m.info.etaMinutes[1] })}</dd>
              </div>
              <div>
                <dt>{t('spec-multiplier', { defaultValue: 'Fare multiplier' })}</dt>
                <dd dir="ltr">{t('fact-multiplier', { defaultValue: '×{{n}}', n: m.info.fareMultiplier })}</dd>
              </div>
            </dl>
          </section>

          <section className="mp-sec" aria-labelledby="mp-fares-h">
            <p className="mp-kicker">{t('model-fares-kicker', { defaultValue: 'What it costs' })}</p>
            <h2 className="mp-h2" id="mp-fares-h">
              {t('model-fares-title', { defaultValue: 'Three trips on the tariff' })}
            </h2>
            <p className="mp-lede">
              {t('model-fares-lede', {
                defaultValue: 'Worked with the same sum the ride page uses, before any tip. Your fare is shown before you book.',
              })}
            </p>
            <table className="mp-table">
              <caption>{t('model-fares-caption', { defaultValue: '{{name}} fares for three reference trips', name: m.info.name })}</caption>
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
                    <td dir="ltr">{formatUsd(fareBreakdown(trip.meters, trip.seconds, m.info.id).totalCents)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>

          <section className="mp-sec" aria-labelledby="mp-ancestry-h">
            <p className="mp-kicker">{t('model-ancestry-kicker', { defaultValue: 'Descended from' })}</p>
            <h2 className="mp-h2" id="mp-ancestry-h">
              {m.copy.ancestor}
            </h2>
            <p className="mp-lede">{m.copy.ancestry}</p>
          </section>

          <nav className="mp-neighbours" aria-label={t('model-neighbours', { defaultValue: 'More of the showroom' })}>
            <CarsLink to={`/rmh-cars/models/${prev.slug}`} className="mp-neighbour" rel="prev">
              <span className="mp-kicker">{t('model-prev', { defaultValue: 'Previous door' })}</span>
              <span className="mp-neighbour-name">{prev.info.name}</span>
              <span>{prev.copy.epithet}</span>
            </CarsLink>
            <CarsLink to={`/rmh-cars/models/${next.slug}`} className="mp-neighbour mp-neighbour-next" rel="next">
              <span className="mp-kicker">{t('model-next', { defaultValue: 'Next door' })}</span>
              <span className="mp-neighbour-name">{next.info.name}</span>
              <span>{next.copy.epithet}</span>
            </CarsLink>
          </nav>

          <footer className="mp-close">
            <p className="mp-close-line">{t('model-closing', { defaultValue: '{{name}} is in the yard.', name: m.info.name })}</p>
            <div className="mp-actions">
              <Cta to="/rmh-cars/ride">{t('model-book', { defaultValue: 'Book {{name}}', name: m.info.name })}</Cta>
              <Cta to="/rmh-cars/drive" variant="line">
                {t('model-drive', { defaultValue: 'Drive {{name}}', name: m.info.name })}
              </Cta>
            </div>
          </footer>
        </div>
      </div>
    </div>
  );
}
