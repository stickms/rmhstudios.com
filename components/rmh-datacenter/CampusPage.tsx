/**
 * /rmh-datacenter/facilities/<id> — one campus, as its own page: the reliquary opened.
 *
 * Everything on it is read from the checked-in tables: the figures from `lib/datacenter/campuses.ts`, the latency to
 * the other five campuses from `lib/datacenter/network.ts` (the same matrix the Network page prints, so the two can
 * never disagree), and the words from `campus-copy.ts`. The route validates the slug before this renders.
 */
import { useTranslation } from 'react-i18next';
import { CAMPUSES, PUE_TARGET, campusById, meterUnits } from '@/lib/datacenter/campuses';
import type { CampusId } from '@/lib/datacenter/campus-ids';
import { rtt } from '@/lib/datacenter/network';
import { HallDiagram } from './HallDiagram';
import { OrganMeter, RoseWindow } from './ornament';
import { Cartouche, Cartouches, ClosingBand, Cta, DcLink, Divider, Frame, Ledger, LedgerRow, SectionHead } from './shared';
import { Draw } from './motion/Draw';
import { Rise } from './motion/Rise';
import { useCampusNames } from './useCampusNames';
import { useCampusCopy, useCoolingLabels, useSupplyLabels } from './campus-copy';
import { campusLobes } from './glass';
import { Flip3D } from '@/components/venture-fx';

/** The PUE floor an efficiency bar is drawn against, as on the Power page. */
const WORST_PUE = 1.4;

export function CampusPage({ id }: { id: CampusId }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const copy = useCampusCopy();
  const supply = useSupplyLabels();
  const cooling = useCoolingLabels();
  const c = campusById(id)!;
  const idx = CAMPUSES.findIndex((x) => x.id === id);
  const prev = CAMPUSES[(idx + CAMPUSES.length - 1) % CAMPUSES.length]!;
  const next = CAMPUSES[(idx + 1) % CAMPUSES.length]!;
  const latency = CAMPUSES.filter((x) => x.id !== id)
    .map((x) => ({ campus: x, ms: rtt(c.code, x.code) ?? 0 }))
    .sort((a, b) => a.ms - b.ms);

  return (
    <>
      <header className="dc-phero has-art dc-campus-hero">
        <div className="dc-wrap dc-phero-inner">
          <Rise className="dc-phero-copy">
            <p className="dc-kicker">
              <DcLink to="/rmh-datacenter/facilities" className="dc-link">
                {t('fac-title', { defaultValue: 'Facilities' })}
              </DcLink>{' '}
              · <span className="dc-mono">{c.code}</span> · {c.region}
            </p>
            <h1 className="dc-display">{names[id]}</h1>
            <p className="dc-lede dc-illuminated">{copy[id].desc}</p>
          </Rise>
          <div className="dc-phero-art">
            {/* The reliquary turns over on hover, tap or focus: the hall on the front, its inscription behind. */}
            <Flip3D
              className="dc-relic-flip"
              label={t('campus-flip-label', { defaultValue: 'The {{code}} reliquary: turn it over', code: c.code })}
              front={
                <Frame className="dc-campus-relic">
                  <Draw duration={2}>
                    <HallDiagram
                      spec={c.hall}
                      className="dc-campus-hall"
                      label={t('fac-hall-label', {
                        defaultValue: '{{code}}: a hall {{length}} m long, {{width}} m across and {{height}} m to the roof.',
                        code: c.code,
                        length: c.hall.length,
                        width: c.hall.width,
                        height: c.hall.height,
                      })}
                    />
                  </Draw>
                  <p className="dc-caption">
                    {t('hero-hall-caption', {
                      defaultValue: '{{code}} · {{length}} m × {{width}} m × {{height}} m',
                      code: c.code,
                      length: c.hall.length,
                      width: c.hall.width,
                      height: c.hall.height,
                    })}
                  </p>
                </Frame>
              }
              back={
                <Frame className="dc-campus-relic dc-relic-back">
                  <p className="dc-kicker">{t('campus-relic-kicker', { defaultValue: 'Inscribed on the reliquary' })}</p>
                  <p className="dc-relic-code dc-mono">{c.code}</p>
                  <dl className="dc-relic-lines">
                    <div>
                      <dt>{t('campus-relic-opened', { defaultValue: 'Opened' })}</dt>
                      <dd className="dc-mono">{c.opened}</dd>
                    </div>
                    <div>
                      <dt>{t('campus-relic-carriers', { defaultValue: 'Carriers in the meet-me room' })}</dt>
                      <dd className="dc-mono">{c.carriers}</dd>
                    </div>
                    <div>
                      <dt>{t('campus-relic-land', { defaultValue: 'Land banked' })}</dt>
                      <dd className="dc-mono">{c.landBankMw} MW</dd>
                    </div>
                  </dl>
                </Frame>
              }
            />
          </div>
        </div>
      </header>

      <section className="dc-sec dc-sec-tight">
        <div className="dc-wrap">
          <Cartouches>
            <Cartouche
              label={t('fac-stat-power', { defaultValue: 'Contracted' })}
              value={`${c.megawatts} MW`}
              count={{ value: c.megawatts, suffix: ' MW' }}
              note={t('campus-stat-power-desc', { defaultValue: 'Utility capacity on this campus' })}
              tone="load"
            />
            <Cartouche
              label={t('fac-stat-halls', { defaultValue: 'Halls' })}
              value={String(c.halls)}
              note={t('fac-stat-halls-desc', { defaultValue: 'Independently powered and cooled' })}
            />
            <Cartouche
              label={t('spec-pue', { defaultValue: 'PUE (TTM)' })}
              value={c.pue.toFixed(2)}
              note={
                c.pue > PUE_TARGET
                  ? t('campus-pue-over', { defaultValue: 'Above the 1.20 target, and published anyway' })
                  : t('campus-pue-under', { defaultValue: 'Inside the 1.20 target' })
              }
            />
            <Cartouche
              label={t('campus-stat-carriers', { defaultValue: 'Carriers' })}
              value={String(c.carriers)}
              count={{ value: c.carriers }}
              note={t('campus-stat-carriers-desc', { defaultValue: 'Fibre entering the building' })}
            />
          </Cartouches>
        </div>
      </section>

      <section className="dc-sec">
        <div className="dc-wrap dc-split">
          <div>
            <SectionHead
              kicker={t('campus-floor-kicker', { defaultValue: 'On the floor' })}
              heading={t('campus-floor-heading', { defaultValue: 'What the engineer who runs it would show you' })}
              lede={copy[id].floor}
            />
            <Ledger>
              <LedgerRow term={t('campus-opened', { defaultValue: 'Opened' })}>
                <span className="dc-mono">{c.opened}</span>
              </LedgerRow>
              <LedgerRow term={t('spec-tier', { defaultValue: 'Design standard' })}>{c.tier}</LedgerRow>
              <LedgerRow term={t('spec-cooling', { defaultValue: 'Cooling' })}>
                {cooling[c.cooling]} — {copy[id].cooling}
              </LedgerRow>
              <LedgerRow term={t('campus-supply', { defaultValue: 'Power supply' })}>{supply[c.supply]}</LedgerRow>
              <LedgerRow term={t('campus-renewable', { defaultValue: 'Renewable share' })}>
                <span className="dc-mono">{Math.round(c.renewable * 100)}%</span>
              </LedgerRow>
              <LedgerRow term={t('campus-wue', { defaultValue: 'WUE (TTM)' })}>
                <span className="dc-mono">{c.wue.toFixed(2)} L/kWh</span>
              </LedgerRow>
              <LedgerRow term={t('campus-landbank', { defaultValue: 'Land banked' })}>
                <span className="dc-mono">{c.landBankMw} MW</span>
              </LedgerRow>
              <LedgerRow term={t('spec-certs', { defaultValue: 'Attestations' })}>{c.certs}</LedgerRow>
              <LedgerRow term={t('spec-access', { defaultValue: 'Access' })}>
                {t('spec-access-value', {
                  defaultValue: 'Five layers, mantrap, biometric at the cage, escorted remote hands 24/7',
                })}
              </LedgerRow>
            </Ledger>
          </div>
          <div className="dc-stack">
            <Frame>
              <p className="dc-kicker">{t('campus-meters', { defaultValue: 'Readings' })}</p>
              <OrganMeter
                label={t('spec-capacity', { defaultValue: 'Committed capacity' })}
                value={`${Math.round(c.committed * 100)}%`}
                ratio={c.committed}
                pressure={c.pressure}
              />
              <OrganMeter
                label={t('campus-efficiency', { defaultValue: 'Efficiency against a 1.40 floor' })}
                value={c.pue.toFixed(2)}
                ratio={(WORST_PUE - c.pue) / (WORST_PUE - 1)}
                tone={c.pue > PUE_TARGET ? 'warning' : 'gilt'}
              />
              <OrganMeter
                label={t('campus-renewable', { defaultValue: 'Renewable share' })}
                value={`${Math.round(c.renewable * 100)}%`}
                ratio={c.renewable}
              />
            </Frame>
            <Draw className="dc-campus-rose">
              <RoseWindow
                lobes={campusLobes()}
                focus={c.code}
                lit={meterUnits(c.committed)}
                label={t('campus-rose-label', {
                  defaultValue:
                    'The estate’s rose window with {{code}} lit: its lobe glazed by its PUE, and {{pct}}% of the inner ring leafed for its committed capacity.',
                  code: c.code,
                  pct: Math.round(c.committed * 100),
                })}
              />
            </Draw>
          </div>
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('net-s1-kicker', { defaultValue: 'Latency' })}
            heading={t('campus-latency-heading', { defaultValue: 'How far the other five are, over our own fibre' })}
            lede={t('campus-latency-lede', {
              defaultValue: 'Median round trip over the backbone, from the 90-day sample on the Network page.',
            })}
          />
          <Rise as="ol" stagger className="dc-latency">
            {latency.map(({ campus, ms }) => (
              <li key={campus.id}>
                <DcLink to={`/rmh-datacenter/facilities/${campus.id}`} className="dc-latency-row">
                  <span className="dc-mono dc-latency-code">{campus.code}</span>
                  <span className="dc-latency-name">{names[campus.id]}</span>
                  <span className="dc-latency-bar" aria-hidden="true">
                    <span style={{ inlineSize: `${Math.min(100, (ms / 330) * 100)}%` }} />
                  </span>
                  <span className="dc-mono dc-latency-ms">
                    {t('campus-ms', { defaultValue: '{{ms}} ms', ms })}
                  </span>
                </DcLink>
              </li>
            ))}
          </Rise>
        </div>
      </section>

      <nav className="dc-sec dc-sec-tight" aria-label={t('campus-pager-label', { defaultValue: 'Other campuses' })}>
        <div className="dc-wrap dc-pager">
          <DcLink to={`/rmh-datacenter/facilities/${prev.id}`} className="dc-pager-link">
            <span className="dc-kicker">{t('campus-prev', { defaultValue: 'Previous campus' })}</span>
            <span className="dc-h3">{names[prev.id]}</span>
          </DcLink>
          <DcLink to={`/rmh-datacenter/facilities/${next.id}`} className="dc-pager-link is-next">
            <span className="dc-kicker">{t('campus-next', { defaultValue: 'Next campus' })}</span>
            <span className="dc-h3">{names[next.id]}</span>
          </DcLink>
        </div>
      </nav>

      <ClosingBand
        kicker={t('fac-cta-kicker', { defaultValue: 'Site tour' })}
        heading={t('campus-cta-heading', { defaultValue: 'Walk {{name}} before you sign for it', name: names[id] })}
        body={t('fac-cta-body', {
          defaultValue:
            'Tours run on weekday mornings at every campus, escorted by the engineer who runs that floor rather than by a salesperson.',
        })}
      >
        <Cta to="/rmh-datacenter/contact" intent="Site tour">
          {t('book-a-tour', { defaultValue: 'Book a tour' })}
        </Cta>
        <Cta to="/rmh-datacenter/contact" variant="line">
          {t('request-capacity', { defaultValue: 'Request capacity' })}
        </Cta>
      </ClosingBand>
    </>
  );
}
