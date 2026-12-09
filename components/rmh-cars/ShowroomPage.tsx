/**
 * The showroom: a coachbuilder's drawing office. Seven bodies on one sheet at one scale, with sheet furniture (zone
 * letters, a border, a title block) and a sorting control: choose Length, Seats, Pickup or Fare and the sheet re-lays
 * itself; "Overlay at one scale" stacks all seven on one ground line. The turntable is the Model room below the sheet.
 *
 * Complete in server HTML. The re-lay is a CSS transition on each row's offset, so it is instant under reduced motion.
 */
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Switch } from '@/components/ui/switch';
import { Tabs } from '@/components/ui/tabs';
import type { ModelSlug } from '@/lib/rmh-cars/site';
import { formatMetres } from '@/lib/rmh-cars/specs';
import { CarsLink, Cta } from './shared';
import { Elevation } from './Elevation';
import { Turntable } from './Turntable';
import { useModels, type MewsModel } from './models';

type Axis = 'length' | 'seats' | 'pickup' | 'fare';

const ZONES = ['A', 'B', 'C', 'D', 'E', 'F', 'G'] as const;

function axisValue(m: MewsModel, axis: Axis): number {
  switch (axis) {
    case 'length':
      return m.dims.length;
    case 'seats':
      return m.info.seats;
    case 'pickup':
      return (m.info.etaMinutes[0] + m.info.etaMinutes[1]) / 2;
    case 'fare':
      return m.info.fareMultiplier;
  }
}

export function ShowroomPage() {
  const { t } = useTranslation('c-rmh-cars');
  const fmt = useLocaleFormat();
  const models = useModels();
  const [axis, setAxis] = useState<Axis>('length');
  const [overlay, setOverlay] = useState(false);
  const [selected, setSelected] = useState<ModelSlug>('x');
  const active = models.find((m) => m.slug === selected) ?? models[0]!;

  const order = useMemo(() => {
    const idx = models.map((m, i) => ({ m, i }));
    idx.sort((a, b) => axisValue(a.m, axis) - axisValue(b.m, axis) || a.i - b.i);
    return idx.map((e) => e.m.slug);
  }, [models, axis]);
  const max = Math.max(...models.map((m) => axisValue(m, axis)));

  const axes: { id: Axis; label: string }[] = [
    { id: 'length', label: t('sort-length', { defaultValue: 'Length' }) },
    { id: 'seats', label: t('sort-seats', { defaultValue: 'Seats' }) },
    { id: 'pickup', label: t('sort-pickup', { defaultValue: 'Pickup' }) },
    { id: 'fare', label: t('sort-fare', { defaultValue: 'Fare' }) },
  ];
  const figure = (m: MewsModel): string =>
    axis === 'length'
      ? formatMetres(m.dims.length)
      : axis === 'seats'
        ? t('fact-seat-count', { defaultValue_one: '{{n}} seat', defaultValue_other: '{{n}} seats', count: m.info.seats, n: fmt.number(m.info.seats) })
        : axis === 'pickup'
          ? t('fact-eta', { defaultValue: '{{min}}–{{max}} min', min: m.info.etaMinutes[0], max: m.info.etaMinutes[1] })
          : t('fact-multiplier', { defaultValue: '×{{n}}', n: m.info.fareMultiplier });
  const label = (m: MewsModel) =>
    t('sheet-body-label-count', {
      defaultValue_one: '{{name}}, {{length}}, {{seats}} seat: view the model',
      defaultValue_other: '{{name}}, {{length}}, {{seats}} seats: view the model',
      count: m.info.seats,
      name: m.info.name,
      length: formatMetres(m.dims.length),
      seats: fmt.number(m.info.seats),
    });

  return (
    <div className="rmhc-pg ms-page" data-pg="models">
      <div className="ms-wrap">
        <header className="ms-head rmhc-head">
          <p className="rmhc-head-kicker">{t('showroom-sheet-kicker', { defaultValue: 'Drawing office, sheet 1 of 1' })}</p>
          <h1 className="rmhc-head-title">{t('showroom-sheet-title', { defaultValue: 'The showroom' })}</h1>
          <p className="ms-lede rmhc-lede">
            {t('showroom-line', {
              defaultValue:
                'Every vehicle the rideshare dispatches is drawn from the same few cross-sections down its centreline. Turn one on the turntable, then open its door for the full draught.',
            })}
          </p>
        </header>

        <section className="ms-sheet" aria-labelledby="ms-sheet-h">
          <div className="ms-zones" aria-hidden="true">
            {ZONES.map((z) => (
              <span key={z}>{z}</span>
            ))}
          </div>
          <div className="ms-controls rmhc-site-tokens">
            <h2 className="ms-h2" id="ms-sheet-h">
              {t('showroom-sheet-h', { defaultValue: 'Seven bodies, one hull, one scale' })}
            </h2>
            <Tabs
              tabs={axes}
              value={axis}
              onChange={(id) => setAxis(id as Axis)}
              sheet={false}
              aria-label={t('sort-label', { defaultValue: 'Sort the sheet by' })}
              className="ms-tabs"
            />
            <label className="ms-overlay-toggle">
              <Switch checked={overlay} onCheckedChange={setOverlay} aria-label={t('overlay-label', { defaultValue: 'Overlay at one scale' })} />
              <span>{t('overlay-label', { defaultValue: 'Overlay at one scale' })}</span>
            </label>
          </div>

          {overlay ? (
            <div className="ms-overlay">
              <div className="ms-overlay-stack" aria-hidden="true">
                {models.map((m) => (
                  <Elevation key={m.slug} spec={m.body} frame="fleet" className="ms-overlay-car" />
                ))}
              </div>
              <p className="ms-note">
                {t('overlay-note', {
                  defaultValue: 'All seven on one ground line, drawn in metres: one hull, seven bodies.',
                })}
              </p>
              <ul className="ms-legend">
                {models.map((m) => (
                  <li key={m.slug}>
                    <CarsLink to={`/rmh-cars/models/${m.slug}`} className="ms-name" aria-label={label(m)}>
                      <span className="ms-name-main">{m.info.name}</span>
                      <span className="ms-name-epithet">{m.copy.epithet}</span>
                    </CarsLink>
                  </li>
                ))}
              </ul>
            </div>
          ) : (
            <ol className="ms-rows" style={{ '--ms-n': models.length } as React.CSSProperties}>
              {models.map((m) => {
                const rank = order.indexOf(m.slug);
                const v = axisValue(m, axis);
                return (
                  <li key={m.slug} className="ms-row" data-model={m.slug} style={{ '--ms-i': rank, '--ms-bar': v / max } as React.CSSProperties}>
                    <span className="ms-zone" aria-hidden="true">
                      {ZONES[rank]}
                    </span>
                    <Elevation spec={m.body} frame="fleet" dims className="ms-car" />
                    <CarsLink to={`/rmh-cars/models/${m.slug}`} className="ms-name" aria-label={label(m)}>
                      <span className="ms-name-main">{m.info.name}</span>
                      <span className="ms-name-epithet">{m.copy.epithet}</span>
                    </CarsLink>
                    <span className="ms-figure">
                      <span className="ms-bar" aria-hidden="true" />
                      <span className="ms-value" dir="ltr">
                        {figure(m)}
                      </span>
                    </span>
                  </li>
                );
              })}
            </ol>
          )}
          <p className="ms-sheetnote">
            {t('showroom-sheet-note', {
              defaultValue: 'Drawn from the hull sections. The shortest body is {{short}} long and the longest {{long}}.',
              short: formatMetres(Math.min(...models.map((m) => m.dims.length))),
              long: formatMetres(Math.max(...models.map((m) => m.dims.length))),
            })}
          </p>
        </section>

        <section className="ms-room" aria-labelledby="ms-room-h">
          <div className="ms-room-main rmhc-site-tokens">
            <h2 className="ms-h2" id="ms-room-h">
              {t('showroom-picker', { defaultValue: 'On the turntable' })}
            </h2>
            <div role="radiogroup" aria-labelledby="ms-room-h" className="ms-picker">
              {models.map((m) => (
                <button
                  key={m.slug}
                  type="button"
                  role="radio"
                  aria-checked={m.slug === selected}
                  className="ms-pick"
                  onClick={() => setSelected(m.slug)}
                >
                  <span className="ms-pick-tick" aria-hidden="true">
                    {m.slug === selected ? '■' : '□'}
                  </span>
                  {m.info.name}
                </button>
              ))}
            </div>
            <Turntable model={active} className="ms-stage" />
          </div>

          <div className="ms-block" aria-live="polite">
            <p className="ms-block-h">{t('showroom-block-h', { defaultValue: 'Title block' })}</p>
            <p className="ms-block-name">{active.info.name}</p>
            <p className="ms-block-epithet">{active.copy.epithet}</p>
            <p className="ms-block-blurb">{active.copy.blurb}</p>
            <dl className="ms-block-grid">
              <div>
                <dt>{t('dim-length', { defaultValue: 'Length' })}</dt>
                <dd dir="ltr">{formatMetres(active.dims.length)}</dd>
              </div>
              <div>
                <dt>{t('dim-width', { defaultValue: 'Width' })}</dt>
                <dd dir="ltr">{formatMetres(active.dims.width)}</dd>
              </div>
              <div>
                <dt>{t('dim-height', { defaultValue: 'Height' })}</dt>
                <dd dir="ltr">{formatMetres(active.dims.height)}</dd>
              </div>
              <div>
                <dt>{t('spec-seats', { defaultValue: 'Seats' })}</dt>
                <dd>{active.info.seats}</dd>
              </div>
              <div>
                <dt>{t('spec-pickup', { defaultValue: 'Typical pickup' })}</dt>
                <dd>{t('fact-eta', { defaultValue: '{{min}}–{{max}} min', min: active.info.etaMinutes[0], max: active.info.etaMinutes[1] })}</dd>
              </div>
              <div>
                <dt>{t('spec-multiplier', { defaultValue: 'Fare multiplier' })}</dt>
                <dd dir="ltr">{t('fact-multiplier', { defaultValue: '×{{n}}', n: active.info.fareMultiplier })}</dd>
              </div>
            </dl>
            <Cta to={`/rmh-cars/models/${active.slug}`} variant="line">
              {t('showroom-open', { defaultValue: 'Open the {{name}} door', name: active.info.name })}
            </Cta>
          </div>
        </section>

        <footer className="ms-close">
          <p className="ms-close-line">{t('showroom-closing', { defaultValue: 'Seen enough coachwork? Ride in it.' })}</p>
          <p>{t('showroom-closing-body', { defaultValue: 'Every class in the showroom can be booked from the ride page.' })}</p>
          <div className="ms-close-actions">
            <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
            <Cta to="/rmh-cars/fares" variant="line">
              {t('home-tariff-cta', { defaultValue: 'Read the tariff' })}
            </Cta>
          </div>
        </footer>
      </div>
    </div>
  );
}
