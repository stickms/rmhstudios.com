/**
 * /rmh-datacenter/sla — the service levels, the credit schedule and a calculator that applies it.
 *
 * The schedule, the allowances and the calculator all run on `lib/datacenter/sla.ts`, so the table a customer reads and
 * the credit the calculator gives cannot drift apart. The calculator is client-only arithmetic: nothing is sent.
 */
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  CREDIT_TIERS,
  POWER_COOLING_SLA,
  RESPONSE_MINUTES,
  allowance,
  availability,
  creditFor,
} from '@/lib/datacenter/sla';
import { Cartouche, Cartouches, ClosingBand, Cta, Divider, Frame, Ledger, LedgerRow, PageHero, SectionHead } from './shared';
import { Rise } from './motion/Rise';
import { Genie } from '@/components/venture-fx';

/** Availability as a percentage with enough places to tell 99.999 from 99.998. */
function pct(a: number): string {
  return `${(a * 100).toFixed(4).replace(/0+$/, '').replace(/\.$/, '')}%`;
}

function CreditCalculator() {
  const { t } = useTranslation('c-rmh-datacenter');
  const minutesId = useId();
  const daysId = useId();
  const [minutes, setMinutes] = useState('3');
  const [days, setDays] = useState(30);
  const down = Math.max(0, Number(minutes) || 0) * 60;
  const avail = availability(down, days);
  const credit = creditFor(avail);
  return (
    <Frame className="dc-calc">
      <p className="dc-kicker">{t('sla-calc-kicker', { defaultValue: 'Credit calculator' })}</p>
      <h3 className="dc-h3">{t('sla-calc-heading', { defaultValue: 'A bad month, priced' })}</h3>
      <div className="dc-calc-fields">
        <label className="dc-field" htmlFor={minutesId}>
          <span className="dc-kicker">{t('sla-calc-minutes', { defaultValue: 'Minutes both feeds were down' })}</span>
          <input
            id={minutesId}
            className="dc-input dc-mono"
            type="number"
            inputMode="decimal"
            min={0}
            step="any"
            value={minutes}
            onChange={(e) => setMinutes(e.target.value)}
          />
        </label>
        <label className="dc-field" htmlFor={daysId}>
          <span className="dc-kicker">{t('sla-calc-days', { defaultValue: 'Days in the month' })}</span>
          <select id={daysId} className="dc-input dc-mono" value={days} onChange={(e) => setDays(Number(e.target.value))}>
            {[28, 29, 30, 31].map((d) => (
              <option key={d} value={d}>
                {d}
              </option>
            ))}
          </select>
        </label>
      </div>
      <dl className="dc-calc-out" aria-live="polite">
        <div>
          <dt className="dc-kicker">{t('sla-calc-availability', { defaultValue: 'Availability' })}</dt>
          <dd className="dc-mono">{pct(avail)}</dd>
        </div>
        <div>
          <dt className="dc-kicker">{t('sla-calc-credit', { defaultValue: 'Credit on the affected charge' })}</dt>
          <dd className="dc-mono">{Math.round(credit * 100)}%</dd>
        </div>
      </dl>
    </Frame>
  );
}

export default function SlaPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const allowanceSeconds = allowance(POWER_COOLING_SLA, 30);

  return (
    <>
      <PageHero
        kicker={t('nav-sla', { defaultValue: 'Service levels' })}
        title={t('sla-title', { defaultValue: 'What we sign, and what it costs us when we miss.' })}
        line={t('sla-lede', {
          defaultValue:
            'An availability figure without a credit schedule is a slogan. These are the commitments in the master services agreement, the arithmetic behind the credits, and the things that do not count as an outage, stated before you need them.',
        })}
      />

      <section className="dc-sec dc-sec-tight">
        <div className="dc-wrap">
          <Cartouches>
            <Cartouche
              label={t('sla-stat-power', { defaultValue: 'Power and cooling' })}
              value={pct(POWER_COOLING_SLA)}
              note={t('sla-stat-power-desc', {
                defaultValue: 'About {{s}} seconds a 30-day month',
                s: Math.round(allowanceSeconds),
              })}
            />
            <Cartouche
              label={t('sla-stat-network', { defaultValue: 'Blended transit' })}
              value="100%"
              note={t('sla-stat-network-desc', { defaultValue: 'On diverse ports, both sides up' })}
            />
            <Cartouche
              label={t('sla-stat-p1', { defaultValue: 'P1 remote hands' })}
              value={`${RESPONSE_MINUTES.p1} min`}
              note={t('sla-stat-p1-desc', { defaultValue: 'From ticket to an engineer at the cabinet' })}
              tone="load"
            />
            <Cartouche
              label={t('sla-stat-noc', { defaultValue: 'NOC acknowledgement' })}
              value={`${RESPONSE_MINUTES.noc} min`}
              note={t('sla-stat-noc-desc', { defaultValue: 'At any hour, by a named person' })}
            />
          </Cartouches>
        </div>
      </section>

      <section className="dc-sec">
        <div className="dc-wrap dc-split">
          <div>
            <SectionHead
              kicker={t('sla-credits-kicker', { defaultValue: 'Credits' })}
              heading={t('sla-credits-heading', { defaultValue: 'The schedule, from the first missed minute' })}
              lede={t('sla-credits-lede', {
                defaultValue:
                  'Measured per calendar month, per cabinet feed, from our own metering. A minute is down when both the A and the B feed are out of tolerance at once, or when inlet air leaves the contracted envelope. Losing one side of a 2N pair is not an outage: the cabinet kept running, which is what you bought two sides for.',
              })}
            />
            <Genie className="dc-genie">
              <div className="dc-table-wrap">
                <table className="dc-table">
                  <caption>{t('sla-table-caption', { defaultValue: 'Monthly availability and the credit it earns' })}</caption>
                  <thead>
                    <tr>
                      <th scope="col">{t('sla-th-below', { defaultValue: 'Availability below' })}</th>
                      <th scope="col" className="is-num">
                        {t('sla-th-down', { defaultValue: 'Downtime past, 30 days' })}
                      </th>
                      <th scope="col" className="is-num">
                        {t('sla-th-credit', { defaultValue: 'Credit' })}
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {CREDIT_TIERS.map((tier) => {
                      const s = allowance(tier.below, 30);
                      return (
                        <tr key={tier.below}>
                          <th scope="row" className="dc-mono">
                            {pct(tier.below)}
                          </th>
                          <td className="is-num">
                            {s < 120
                              ? t('sla-seconds', { defaultValue: '{{n}} s', n: Math.round(s) })
                              : t('sla-minutes', { defaultValue: '{{n}} min', n: Math.round(s / 60) })}
                          </td>
                          <td className="is-num">{Math.round(tier.credit * 100)}%</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </Genie>
          </div>
          <CreditCalculator />
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap dc-split">
          <SectionHead
            kicker={t('sla-resp-kicker', { defaultValue: 'Response' })}
            heading={t('sla-resp-heading', { defaultValue: 'Who answers, and how fast' })}
          />
          <Ledger>
            <LedgerRow term={t('sla-p1', { defaultValue: 'P1 · service down' })}>
              {t('sla-p1-desc', {
                defaultValue: 'An engineer at the cabinet within {{n}} minutes, at every campus, at any hour.',
                n: RESPONSE_MINUTES.p1,
              })}
            </LedgerRow>
            <LedgerRow term={t('sla-p2', { defaultValue: 'P2 · degraded' })}>
              {t('sla-p2-desc', {
                defaultValue: 'Working on it within {{n}} minutes, with an update every hour until it is closed.',
                n: RESPONSE_MINUTES.p2,
              })}
            </LedgerRow>
            <LedgerRow term={t('sla-p3', { defaultValue: 'P3 · request' })}>
              {t('sla-p3-desc', {
                defaultValue: 'Scheduled by the next business day; anything over an hour of hands is quoted first.',
              })}
            </LedgerRow>
            <LedgerRow term={t('sla-maint', { defaultValue: 'Maintenance' })}>
              {t('sla-maint-desc', {
                defaultValue:
                  'Planned windows published a quarter ahead. Emergency work announced within {{n}} minutes of the decision, never after it, and never counted against you.',
                n: RESPONSE_MINUTES.emergencyNotice,
              })}
            </LedgerRow>
          </Ledger>
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap dc-split">
          <SectionHead
            kicker={t('sla-excl-kicker', { defaultValue: 'Exclusions' })}
            heading={t('sla-excl-heading', { defaultValue: 'What does not count, said plainly' })}
          />
          <ul className="dc-points">
            <li>{t('sla-excl-1', { defaultValue: 'A single-corded device that lost its one feed. Buy the second cord.' })}</li>
            <li>
              {t('sla-excl-2', {
                defaultValue: 'Load above the contracted kilowatts on a cabinet, once we have told you in writing.',
              })}
            </li>
            <li>{t('sla-excl-3', { defaultValue: 'Work you asked for in a window you approved.' })}</li>
            <li>
              {t('sla-excl-4', {
                defaultValue:
                  'Nothing else. Weather, the utility and our suppliers are our problem, which is why there are two of each.',
              })}
            </li>
          </ul>
        </div>
      </section>

      <ClosingBand
        kicker={t('sla-cta-kicker', { defaultValue: 'In writing' })}
        heading={t('sla-cta-heading', { defaultValue: 'Read the master services agreement first' })}
        body={t('sla-cta-body', {
          defaultValue: 'We send the whole agreement, credits and exclusions included, before the quote rather than after it.',
        })}
      >
        <Cta to="/rmh-datacenter/contact">{t('sla-cta-button', { defaultValue: 'Ask for the agreement' })}</Cta>
        <Cta to="/rmh-datacenter/platform" variant="line">
          {t('see-the-platform', { defaultValue: 'See the platform' })}
        </Cta>
      </ClosingBand>
    </>
  );
}
