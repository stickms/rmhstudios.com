/**
 * The tariff as a taxi meter that prints its receipt. A graphite desk holds a seven-segment fare display and the
 * controls (kilometres, minutes, class); under it one cream receipt strip is the page: the sum, your trip added up
 * line by line, the five terms, the board of every class, where a fare goes and the tips. Every number comes from
 * `lib/rideshare/geo` (through `meterReading`, held equal to the app by a test), so the page cannot drift from the ride
 * app. The estimator folded into the sliders: its function is the meter.
 */
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Slider } from '@/components/ui/slider';
import { Tabs } from '@/components/ui/tabs';
import { FARE_RATES, MAX_TIP_CENTS, PAYOUT_RATES, TIP_PERCENTS, fareBreakdown, formatUsd, payoutBreakdown } from '@/lib/rideshare/geo';
import { METER_DEFAULT, METER_LIMITS, SEGMENTS, meterDigits, meterReading } from '@/lib/rmh-cars/meter';
import type { RideClassId } from '@/lib/rideshare/classes';
import { Cta } from './shared';
import { Crown } from './ornament';
import { useModels } from './models';
import { SAMPLE_TRIPS, tripLabel } from './trips';

/** The worked payout example: a $20.00 fare and a $3.00 tip. */
export const PAYOUT_EXAMPLE = { fareCents: 2000, tipCents: 300 } as const;

const pct = (rate: number) => `${Math.round(rate * 100)}%`;

/** Seven polygons per digit; the unlit ones stay at 8% so the structure reads. */
const SEG_PATHS: Record<string, string> = {
  a: 'M12 4L16 0H44L48 4L44 8H16Z',
  g: 'M12 50L16 46H44L48 50L44 54H16Z',
  d: 'M12 96L16 92H44L48 96L44 100H16Z',
  b: 'M52 6L56 10V44L52 48L48 44V10Z',
  c: 'M52 52L56 56V90L52 94L48 90V56Z',
  f: 'M8 6L12 10V44L8 48L4 44V10Z',
  e: 'M8 52L12 56V90L8 94L4 90V56Z',
};

function Digit({ value }: { value: string | null }) {
  const lit = value ? SEGMENTS[value]! : '';
  return (
    <svg viewBox="0 0 60 100" className="fr-digit" aria-hidden="true" focusable="false">
      {Object.entries(SEG_PATHS).map(([k, d]) => (
        <path key={k} d={d} className={lit.includes(k) ? 'fr-seg fr-seg-on' : 'fr-seg'} />
      ))}
    </svg>
  );
}

function Meter({ cents, label }: { cents: number; label: string }) {
  const digits = meterDigits(cents);
  return (
    <div className="fr-meter" role="img" aria-label={label}>
      <span className="fr-dollar" aria-hidden="true">
        $
      </span>
      <div className="fr-digits" dir="ltr" aria-hidden="true">
        {digits.map((d, i) => (
          <span key={i} className="fr-cell">
            <Digit value={d} />
            {i === digits.length - 3 ? <i className="fr-point" /> : null}
          </span>
        ))}
      </div>
    </div>
  );
}

/** One receipt line: label, a dotted leader, the amount. */
function Line({ label, amount, strong, note }: { label: string; amount?: string; strong?: boolean; note?: string }) {
  return (
    <div className={strong ? 'fr-line fr-line-strong' : 'fr-line'}>
      <dt>
        {label}
        {note ? <span className="fr-line-note">{note}</span> : null}
      </dt>
      <dd className="fr-lead" aria-hidden="true" />
      <dd dir="ltr">{amount}</dd>
    </div>
  );
}

export function FaresPage() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const [km, setKm] = useState<number>(METER_DEFAULT.km);
  const [minutes, setMinutes] = useState<number>(METER_DEFAULT.minutes);
  const [classId, setClassId] = useState<RideClassId>('RMH_X');
  const kmId = useId();
  const minId = useId();

  const cls = models.find((m) => m.info.id === classId)!;
  const r = meterReading(km, minutes, classId);
  const payout = payoutBreakdown(PAYOUT_EXAMPLE.fareCents, PAYOUT_EXAMPLE.tipCents);
  const minimum = payoutBreakdown(FARE_RATES.minimumCents, 0);
  const sorted = [...models].sort((a, b) => a.info.fareMultiplier - b.info.fareMultiplier);
  const isDefault = km === METER_DEFAULT.km && minutes === METER_DEFAULT.minutes && classId === 'RMH_X';
  const fareText = t('fares-meter-reading', { defaultValue: 'Fare {{amount}}', amount: formatUsd(r.totalCents) });

  const terms = [
    {
      id: 'flag',
      mark: 'I',
      title: t('tariff-flag-title', { defaultValue: 'Flag-fall: {{v}}', v: formatUsd(FARE_RATES.baseCents) }),
      body: t('tariff-flag-body', {
        defaultValue: 'Every fare starts from this base, however short the trip. The name comes from the taxi meter’s flag, lowered to start the count.',
      }),
    },
    {
      id: 'distance',
      mark: 'II',
      title: t('tariff-distance-title', { defaultValue: 'Distance: {{v}} a kilometre', v: formatUsd(FARE_RATES.perKmCents) }),
      body: t('tariff-distance-body', {
        defaultValue: 'Measured along the road route between your pickup and drop-off, not as the crow flies, from the same directions the map draws.',
      }),
    },
    {
      id: 'time',
      mark: 'III',
      title: t('tariff-time-title', { defaultValue: 'Time: {{v}} a minute', v: formatUsd(FARE_RATES.perMinCents) }),
      body: t('tariff-time-body', {
        defaultValue: 'The route’s expected driving time. A slow road costs a little more than a fast one of the same length, because it takes the driver longer.',
      }),
    },
    {
      id: 'class',
      mark: 'IV',
      title: t('tariff-class-title', { defaultValue: 'Times the class' }),
      body: t('tariff-class-body', {
        defaultValue: 'The sum is multiplied by the class you choose: {{list}}.',
        list: sorted.map((m) => `${m.info.name} ×${m.info.fareMultiplier}`).join(', '),
      }),
    },
    {
      id: 'minimum',
      mark: 'V',
      title: t('tariff-minimum-title', { defaultValue: 'Never below {{v}}', v: formatUsd(FARE_RATES.minimumCents) }),
      body: t('tariff-minimum-body', {
        defaultValue: 'A very short hop is rounded up to the minimum fare. That is the whole tariff: no surge pricing, no booking fee, no airport supplement.',
      }),
    },
  ];

  return (
    <div className="rmhc-pg fr-page" data-pg="fares">
      <div className="fr-desk">
        <header className="fr-head">
          <p className="fr-kicker">{t('fares-kicker', { defaultValue: 'The tariff' })}</p>
          <h1 className="fr-h1">{t('fares-h1', { defaultValue: 'RMH Cars hire tariff' })}</h1>
          <p className="fr-sum" dir="auto">
            {t('fares-line', {
              defaultValue: '({{base}} + {{perKm}} a km + {{perMin}} a minute) × the class, never less than {{min}}. Shown before you book, charged after you arrive.',
              base: formatUsd(FARE_RATES.baseCents),
              perKm: formatUsd(FARE_RATES.perKmCents),
              perMin: formatUsd(FARE_RATES.perMinCents),
              min: formatUsd(FARE_RATES.minimumCents),
            })}
          </p>
        </header>

        <section className="fr-instrument" aria-label={t('fares-meter-label', { defaultValue: 'Fare meter' })}>
          <Meter cents={r.totalCents} label={fareText} />
          <p className="fr-meter-status" aria-live="polite">
            <span className="fr-sr">{fareText}. </span>
            {r.minimumApplied ? (
              <span className="fr-minflag">
                <span aria-hidden="true">◼ </span>
                {t('fares-minimum-applied', { defaultValue: 'Minimum applied' })}
              </span>
            ) : (
              <span>{t('fares-meter-trip', { defaultValue: '{{km}} km, {{min}} min, {{name}}', km, min: minutes, name: cls.info.name })}</span>
            )}
          </p>

          <div className="fr-controls rmhc-site-tokens">
            <div className="fr-control">
              <label htmlFor={kmId} className="fr-control-label">
                {t('fares-km', { defaultValue: 'Distance' })}
                <output htmlFor={kmId}>{t('estimator-km', { defaultValue: '{{km}} km', km })}</output>
              </label>
              <Slider
                id={kmId}
                min={METER_LIMITS.km[0]}
                max={METER_LIMITS.km[1]}
                step={1}
                value={[km]}
                onValueChange={(v) => setKm(v[0] ?? km)}
                aria-label={t('fares-km', { defaultValue: 'Distance' })}
              />
            </div>
            <div className="fr-control">
              <label htmlFor={minId} className="fr-control-label">
                {t('fares-minutes', { defaultValue: 'Driving time' })}
                <output htmlFor={minId}>{t('fares-min-value', { defaultValue: '{{min}} min', min: minutes })}</output>
              </label>
              <Slider
                id={minId}
                min={METER_LIMITS.minutes[0]}
                max={METER_LIMITS.minutes[1]}
                step={1}
                value={[minutes]}
                onValueChange={(v) => setMinutes(v[0] ?? minutes)}
                aria-label={t('fares-minutes', { defaultValue: 'Driving time' })}
              />
            </div>
            <div className="fr-control fr-control-wide">
              <span className="fr-control-label">{t('estimator-class', { defaultValue: 'Class' })}</span>
              <Tabs
                tabs={models.map((m) => ({ id: m.info.id, label: m.info.name }))}
                value={classId}
                onChange={(id) => setClassId(id as RideClassId)}
                sheet={false}
                aria-label={t('estimator-class', { defaultValue: 'Class' })}
              />
            </div>
            <Button
              type="button"
              variant="default"
              disabled={isDefault}
              className="fr-reset"
              onClick={() => {
                setKm(METER_DEFAULT.km);
                setMinutes(METER_DEFAULT.minutes);
                setClassId('RMH_X');
              }}
            >
              {t('fares-reset', { defaultValue: 'Reset to {{km}} km, {{min}} min', km: METER_DEFAULT.km, min: METER_DEFAULT.minutes })}
            </Button>
          </div>
        </section>

        <article className="fr-strip rmhc-paper">
          <header className="fr-strip-head">
            <Crown className="fr-crown" />
            <p className="fr-strip-title">{t('fares-strip-title', { defaultValue: 'Receipt' })}</p>
            <p>{t('fares-strip-sub', { defaultValue: 'Your trip, added up' })}</p>
          </header>

          <dl className="fr-lines" aria-label={t('fares-trip-label', { defaultValue: 'Your trip, line by line' })}>
            <Line label={t('fares-line-flag', { defaultValue: 'Flag-fall' })} amount={formatUsd(r.flagCents)} />
            <Line
              label={t('fares-line-distance', { defaultValue: 'Distance' })}
              note={t('fares-line-distance-note', { defaultValue: '{{km}} km at {{rate}}', km, rate: formatUsd(FARE_RATES.perKmCents) })}
              amount={formatUsd(r.distanceCents)}
            />
            <Line
              label={t('fares-line-time', { defaultValue: 'Time' })}
              note={t('fares-line-time-note', { defaultValue: '{{min}} min at {{rate}}', min: minutes, rate: formatUsd(FARE_RATES.perMinCents) })}
              amount={formatUsd(r.timeCents)}
            />
            <Line label={t('fares-line-subtotal', { defaultValue: 'Sum' })} amount={formatUsd(r.subtotalCents)} />
            <Line
              label={t('fares-line-class', { defaultValue: 'Class' })}
              note={`${cls.info.name} ×${r.multiplier}`}
              amount={formatUsd(Math.round(r.subtotalCents * r.multiplier))}
            />
            {r.minimumApplied ? (
              <Line label={t('fares-line-minimum', { defaultValue: 'Minimum fare' })} amount={formatUsd(FARE_RATES.minimumCents)} />
            ) : null}
            <Line label={t('fares-line-total', { defaultValue: 'Total' })} amount={formatUsd(r.totalCents)} strong />
          </dl>
          {r.minimumApplied ? (
            <p className="fr-stamp">
              <span aria-hidden="true">◼ </span>
              {t('fares-minimum-applied', { defaultValue: 'Minimum applied' })}
            </p>
          ) : null}

          <section className="fr-sec" aria-labelledby="fr-terms-h">
            <h2 className="fr-h2" id="fr-terms-h">
              {t('tariff-chapters-label', { defaultValue: 'The fare, term by term' })}
            </h2>
            <ol className="fr-terms">
              {terms.map((term) => (
                <li key={term.id}>
                  <p className="fr-term-title">
                    <span className="fr-term-mark" aria-hidden="true">
                      {term.mark}
                    </span>{' '}
                    {term.title}
                  </p>
                  <p className="fr-term-body">{term.body}</p>
                </li>
              ))}
            </ol>
          </section>

          <section className="fr-sec" aria-labelledby="fr-board-h">
            <h2 className="fr-h2" id="fr-board-h">
              {t('fares-table-title', { defaultValue: 'Every class, three trips' })}
            </h2>
            <p className="fr-note">{t('fares-table-lede', { defaultValue: 'Before tips. Real trips are priced from their own route.' })}</p>
            <div className="fr-table-scroll">
              <table className="fr-table">
                <caption className="fr-sr">{t('fares-table-caption', { defaultValue: 'Fares by class for three reference trips' })}</caption>
                <thead>
                  <tr>
                    <th scope="col">{t('col-class', { defaultValue: 'Class' })}</th>
                    {SAMPLE_TRIPS.map((trip) => (
                      <th key={trip.id} scope="col">
                        {tripLabel(t, trip.id)}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {models.map((m) => (
                    <tr key={m.slug}>
                      <th scope="row">{m.info.name}</th>
                      {SAMPLE_TRIPS.map((trip) => (
                        <td key={trip.id} dir="ltr">
                          {formatUsd(fareBreakdown(trip.meters, trip.seconds, m.info.id).totalCents)}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>

          <section className="fr-sec" aria-labelledby="fr-payout-h">
            <h2 className="fr-h2" id="fr-payout-h">
              {t('fares-payout-title', { defaultValue: 'Where a {{fare}} fare goes', fare: formatUsd(PAYOUT_EXAMPLE.fareCents) })}
            </h2>
            <p className="fr-note">
              {t('fares-payout-lede', {
                defaultValue: 'RMH keeps {{fee}} as its service fee. {{ins}} of the fare, at least {{insMin}} a trip, pays for insurance and safety. The driver keeps the rest, and the whole tip.',
                fee: pct(PAYOUT_RATES.serviceFeeRate),
                ins: pct(PAYOUT_RATES.insuranceRate),
                insMin: formatUsd(PAYOUT_RATES.insuranceMinCents),
              })}
            </p>
            <dl className="fr-lines">
              <Line label={t('ledger-fare', { defaultValue: 'Fare paid by the rider' })} amount={formatUsd(payout.fareCents)} />
              <Line label={t('ledger-fee', { defaultValue: 'RMH service fee ({{fee}})', fee: pct(PAYOUT_RATES.serviceFeeRate) })} amount={`−${formatUsd(payout.serviceFeeCents)}`} />
              <Line label={t('ledger-insurance', { defaultValue: 'Insurance and safety ({{ins}})', ins: pct(PAYOUT_RATES.insuranceRate) })} amount={`−${formatUsd(payout.insuranceCents)}`} />
              <Line label={t('ledger-tip', { defaultValue: 'Tip, passed on in full' })} amount={`+${formatUsd(payout.tipCents)}`} />
              <Line label={t('ledger-driver', { defaultValue: 'The driver takes home' })} amount={formatUsd(payout.driverEarningsCents)} strong />
            </dl>
            <p className="fr-note">
              {t('ledger-minimum', {
                defaultValue: 'On a minimum {{min}} fare the insurance floor applies: {{fee}} to RMH, {{ins}} to insurance, {{driver}} to the driver.',
                min: formatUsd(minimum.fareCents),
                fee: formatUsd(minimum.serviceFeeCents),
                ins: formatUsd(minimum.insuranceCents),
                driver: formatUsd(minimum.driverEarningsCents),
              })}
            </p>
          </section>

          <section className="fr-sec" aria-labelledby="fr-tips-h">
            <h2 className="fr-h2" id="fr-tips-h">
              {t('fares-tips-title', { defaultValue: 'Tips' })}
            </h2>
            <p className="fr-note">
              {t('fares-tips-lede', {
                defaultValue: 'After a completed trip the rider is offered {{options}} of the fare, or any amount up to {{max}}. A tip is optional, and none of it is kept by RMH.',
                options: TIP_PERCENTS.filter((p) => p > 0)
                  .map((p) => pct(p))
                  .join(', '),
                max: formatUsd(MAX_TIP_CENTS),
              })}
            </p>
          </section>

          <footer className="fr-strip-foot">
            <p>{t('fares-closing', { defaultValue: 'Price your own route.' })}</p>
            <div className="fr-actions">
              <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
              <Cta to="/rmh-cars/rideshare" variant="line">
                {t('fares-estimator', { defaultValue: 'Try the estimator' })}
              </Cta>
            </div>
          </footer>
        </article>
      </div>
    </div>
  );
}
