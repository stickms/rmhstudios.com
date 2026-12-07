/**
 * The tariff: the fare built term by term (pinned), every class priced for
 * three reference trips, where a fare goes once the trip ends, and how tips
 * work. Every figure is computed from `lib/rideshare/geo.ts`, the same
 * constants the ride page and the server use, so this page cannot drift.
 */
import { useTranslation } from 'react-i18next';
import { FARE_RATES, MAX_TIP_CENTS, PAYOUT_RATES, TIP_PERCENTS, fareBreakdown, formatUsd, payoutBreakdown } from '@/lib/rideshare/geo';
import { useMewsMotion } from './motion/useMewsMotion';
import { PinnedChapters } from './motion/PinnedChapters';
import { ClosingBand, Cta, PageHero, SectionHead } from './shared';
import { FrameOrnament } from './ornament';
import { useModels } from './models';
import { SAMPLE_TRIPS, tripLabel } from './trips';

/** The worked payout example: a $20.00 fare and a $3.00 tip. */
export const PAYOUT_EXAMPLE = { fareCents: 2000, tipCents: 300 } as const;

const pct = (rate: number) => `${Math.round(rate * 100)}%`;

export function FaresPage() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const ref = useMewsMotion<HTMLDivElement>();
  const payout = payoutBreakdown(PAYOUT_EXAMPLE.fareCents, PAYOUT_EXAMPLE.tipCents);
  const minimum = payoutBreakdown(FARE_RATES.minimumCents, 0);

  const chapters = [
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
        list: [...models]
          .sort((a, b) => a.info.fareMultiplier - b.info.fareMultiplier)
          .map((m) => `${m.info.name} ×${m.info.fareMultiplier}`)
          .join(', '),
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
    <div ref={ref} className="rmhc-page">
      <PageHero
        kicker={t('fares-kicker', { defaultValue: 'The tariff' })}
        title={t('fares-title', { defaultValue: 'One sum for every fare' })}
        line={t('fares-line', {
          defaultValue: '({{base}} + {{perKm}} a km + {{perMin}} a minute) × the class, never less than {{min}}. Shown before you book, charged after you arrive.',
          base: formatUsd(FARE_RATES.baseCents),
          perKm: formatUsd(FARE_RATES.perKmCents),
          perMin: formatUsd(FARE_RATES.perMinCents),
          min: formatUsd(FARE_RATES.minimumCents),
        })}
      />

      <PinnedChapters
        label={t('tariff-chapters-label', { defaultValue: 'The fare, term by term' })}
        chapters={chapters.map((c) => ({
          id: c.id,
          mark: c.mark,
          content: (
            <>
              <FrameOrnament />
              <p className="rmhc-kicker">{t('tariff-term', { defaultValue: 'Term {{n}}', n: c.mark })}</p>
              <h2 className="rmhc-title">{c.title}</h2>
              <p className="rmhc-lede">{c.body}</p>
            </>
          ),
        }))}
      />

      <section className="rmhc-sec rmhc-sec-dark">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('fares-table-kicker', { defaultValue: 'The board' })}
            title={t('fares-table-title', { defaultValue: 'Every class, three trips' })}
            lede={t('fares-table-lede', { defaultValue: 'Before tips. Real trips are priced from their own route.' })}
          />
          <div className="rmhc-table-scroll" data-rise="">
            <table className="rmhc-table rmhc-table-wide">
              <caption className="rmhc-caption">{t('fares-table-caption', { defaultValue: 'Fares by class for three reference trips' })}</caption>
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
                      <td key={trip.id}>{formatUsd(fareBreakdown(trip.meters, trip.seconds, m.info.id).totalCents)}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <section className="rmhc-sec">
        <div className="rmhc-wrap rmhc-split">
          <SectionHead
            kicker={t('fares-payout-kicker', { defaultValue: 'After the trip' })}
            title={t('fares-payout-title', { defaultValue: 'Where a {{fare}} fare goes', fare: formatUsd(PAYOUT_EXAMPLE.fareCents) })}
            lede={t('fares-payout-lede', {
              defaultValue: 'RMH keeps {{fee}} as its service fee. {{ins}} of the fare, at least {{insMin}} a trip, pays for insurance and safety. The driver keeps the rest, and the whole tip.',
              fee: pct(PAYOUT_RATES.serviceFeeRate),
              ins: pct(PAYOUT_RATES.insuranceRate),
              insMin: formatUsd(PAYOUT_RATES.insuranceMinCents),
            })}
          />
          <div className="rmhc-frame rmhc-ledger" data-rise="">
            <FrameOrnament />
            <dl>
              <div>
                <dt>{t('ledger-fare', { defaultValue: 'Fare paid by the rider' })}</dt>
                <dd>{formatUsd(payout.fareCents)}</dd>
              </div>
              <div>
                <dt>{t('ledger-fee', { defaultValue: 'RMH service fee ({{fee}})', fee: pct(PAYOUT_RATES.serviceFeeRate) })}</dt>
                <dd>−{formatUsd(payout.serviceFeeCents)}</dd>
              </div>
              <div>
                <dt>{t('ledger-insurance', { defaultValue: 'Insurance and safety ({{ins}})', ins: pct(PAYOUT_RATES.insuranceRate) })}</dt>
                <dd>−{formatUsd(payout.insuranceCents)}</dd>
              </div>
              <div>
                <dt>{t('ledger-tip', { defaultValue: 'Tip, passed on in full' })}</dt>
                <dd>+{formatUsd(payout.tipCents)}</dd>
              </div>
              <div className="rmhc-ledger-total">
                <dt>{t('ledger-driver', { defaultValue: 'The driver takes home' })}</dt>
                <dd>{formatUsd(payout.driverEarningsCents)}</dd>
              </div>
            </dl>
            <p className="rmhc-note">
              {t('ledger-minimum', {
                defaultValue: 'On a minimum {{min}} fare the insurance floor applies: {{fee}} to RMH, {{ins}} to insurance, {{driver}} to the driver.',
                min: formatUsd(minimum.fareCents),
                fee: formatUsd(minimum.serviceFeeCents),
                ins: formatUsd(minimum.insuranceCents),
                driver: formatUsd(minimum.driverEarningsCents),
              })}
            </p>
          </div>
        </div>
      </section>

      <section className="rmhc-sec rmhc-sec-dark">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('fares-tips-kicker', { defaultValue: 'Gratuity' })}
            title={t('fares-tips-title', { defaultValue: 'Tips' })}
            lede={t('fares-tips-lede', {
              defaultValue: 'After a completed trip the rider is offered {{options}} of the fare, or any amount up to {{max}}. A tip is optional, and none of it is kept by RMH.',
              options: TIP_PERCENTS.filter((p) => p > 0)
                .map((p) => pct(p))
                .join(', '),
              max: formatUsd(MAX_TIP_CENTS),
            })}
          />
        </div>
      </section>

      <ClosingBand line={t('fares-closing', { defaultValue: 'Price your own route.' })}>
        <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
        <Cta to="/rmh-cars/rideshare" variant="line">
          {t('fares-estimator', { defaultValue: 'Try the estimator' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
