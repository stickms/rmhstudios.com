/**
 * /rmh-datacenter/power — the power train, the PUE of every campus, and where the heat goes.
 *
 * The train is a pinned scene: the drawing of the two paths from substation to cabinet holds still while the scroll
 * steps through utility, UPS, generation and distribution, and a gilded busbar fills along it with the scroll
 * (`--dc-p`, written by the scene). The per-campus PUE column is read straight from `lib/datacenter/campuses.ts` and
 * sorted here, so this page cannot quietly disagree with the campus pages or with the fleet figure, which is a
 * weighted mean of this column rather than a number somebody typed once.
 *
 * The meters run "better is fuller": the bar is how close a campus is to a perfect 1.00 against a 1.40 floor, and a
 * campus over the 1.20 target is glazed ruby. Singapore stays on the list at 1.28 for the reason the copy gives.
 */
import { useTranslation } from 'react-i18next';
import {
  CAMPUSES,
  FLEET_PUE,
  FLEET_RENEWABLE,
  FLEET_WUE,
  PUE_TARGET,
  TOTAL_HEAT_EXPORT_GWH,
} from '@/lib/datacenter/campuses';
import { OrganMeter } from './ornament';
import { Cartouche, Cartouches, ClosingBand, Cta, DcLink, Divider, Ledger, LedgerRow, PageHero, SectionHead } from './shared';
import { Draw } from './motion/Draw';
import { Rise } from './motion/Rise';
import { ClipReveal } from '@/components/venture-fx';
import { LANCET } from './lancet';
import { PinnedScene } from './motion/PinnedScene';
import { useCampusNames } from './useCampusNames';

/** The ideal a bar is drawn against — a hall that spent nothing on overhead. */
const PERFECT_PUE = 1;
/** Worst plotted, so the scale has a floor a reader can reason about. */
const WORST_PUE = 1.4;

/** 1 at a perfect ratio, 0 at the floor. */
export function efficiency(pue: number): number {
  return (WORST_PUE - pue) / (WORST_PUE - PERFECT_PUE);
}

/** The two paths from the utility to the cabinet, with the station the scene is on lit. */
function Train({ step, labels }: { step: number; labels: string[] }) {
  const xs = [70, 230, 390, 550];
  return (
    <figure className="dc-train" data-step={step}>
      <Draw duration={2}>
        <svg viewBox="0 0 640 320" role="img" aria-label={labels.join(', ')}>
          {[96, 224].map((y, side) => (
            <g key={y} className="dc-train-path">
              <path data-draw pathLength={1} className="dc-train-rail" d={`M30 ${y}H610`} />
              <path className="dc-train-flow" pathLength={1} d={`M30 ${y}H610`} />
              <text className="dc-train-side" x="16" y={y + 5} textAnchor="middle">
                {side === 0 ? 'A' : 'B'}
              </text>
            </g>
          ))}
          {xs.map((x, i) => (
            <g key={x} className={`dc-train-station${step === -1 || step === i ? ' is-lit' : ''}`}>
              <rect data-gild x={x - 34} y="70" width="68" height="52" rx="4" />
              <rect data-draw pathLength={1} x={x - 34} y="70" width="68" height="52" rx="4" />
              <rect data-gild x={x - 34} y="198" width="68" height="52" rx="4" />
              <rect data-draw pathLength={1} x={x - 34} y="198" width="68" height="52" rx="4" />
              <path data-draw pathLength={1} d={`M${x} 122V198`} className="dc-train-tie" />
              <text x={x} y="160" textAnchor="middle" className="dc-train-label">
                {labels[i]}
              </text>
            </g>
          ))}
          <g className="dc-train-cabinet">
            <rect data-draw pathLength={1} x="590" y="40" width="40" height="240" rx="3" />
            {Array.from({ length: 10 }, (_, i) => (
              <rect key={i} data-gild x="596" y={52 + i * 22} width="28" height="14" rx="1.5" />
            ))}
          </g>
        </svg>
      </Draw>
    </figure>
  );
}

export default function PowerPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const ranked = [...CAMPUSES].sort((a, b) => a.pue - b.pue);

  const stations = [
    {
      id: 'train-utility',
      label: t('pow-utility', { defaultValue: 'Utility' }),
      body: t('pow-utility-desc', {
        defaultValue:
          'Two feeds from separate substations on separate transmission paths at the four largest campuses; a single feed with a second ring connection at the two smallest.',
      }),
    },
    {
      id: 'train-ups',
      label: t('pow-ups', { defaultValue: 'UPS' }),
      body: t('pow-ups-desc', {
        defaultValue:
          'Two independent 2N lithium-ion trains per hall, each holding the full load for eight minutes — long enough for the generators, and short enough that nobody is tempted to treat the battery as a plan.',
      }),
    },
    {
      id: 'train-generation',
      label: t('pow-gen', { defaultValue: 'Generation' }),
      body: t('pow-gen-desc', {
        defaultValue:
          'N+1 diesel plant with 72 hours of fuel on site and two contracted resupply routes. Started under load monthly and run to full rated output twice a year.',
      }),
    },
    {
      id: 'train-distribution',
      label: t('pow-dist', { defaultValue: 'Distribution' }),
      body: t('pow-dist-desc', {
        defaultValue:
          'A+B busway to every cabinet, metered per outlet, with the readings exposed in the portal and over the API at one-minute resolution.',
      }),
    },
  ];

  return (
    <>
      <PageHero
        kicker={t('pow-title', { defaultValue: 'Power & cooling' })}
        title={t('pow-description', { defaultValue: 'Where the watts go, published per campus with the worst one included.' })}
        line={t('pow-lede', {
          defaultValue:
            'Two utility feeds, two UPS trains, two generator plants and a cooling loop designed to survive losing half of itself. Everything below is a trailing twelve-month figure, which means it includes the heat waves.',
        })}
      />

      <section className="dc-sec dc-sec-tight">
        <div className="dc-wrap">
          <ClipReveal shape={LANCET} className="dc-lancet">
            <Cartouches>
              <Cartouche
                label={t('pow-stat-pue', { defaultValue: 'Fleet PUE' })}
                value={FLEET_PUE.toFixed(2)}
                note={t('pow-stat-pue-desc', { defaultValue: 'Trailing twelve months, weighted by load' })}
              />
              <Cartouche
                label={t('pow-stat-renew', { defaultValue: 'Renewable' })}
                value={`${Math.round(FLEET_RENEWABLE * 100)}%`}
                count={{ value: Math.round(FLEET_RENEWABLE * 100), suffix: '%' }}
                note={t('pow-stat-renew-desc', { defaultValue: 'On PPAs, not unbundled certificates' })}
              />
              <Cartouche
                label={t('pow-stat-wue', { defaultValue: 'Fleet WUE' })}
                value={FLEET_WUE.toFixed(2)}
                note={t('pow-stat-wue-desc', { defaultValue: 'Litres of water per kWh of IT load' })}
                tone="load"
              />
              <Cartouche
                label={t('pow-stat-heat', { defaultValue: 'Heat exported' })}
                value={`${TOTAL_HEAT_EXPORT_GWH} GWh`}
                count={{ value: TOTAL_HEAT_EXPORT_GWH, suffix: ' GWh' }}
                note={t('pow-stat-heat-desc', { defaultValue: 'Into district heating, last twelve months' })}
                tone="load"
              />
            </Cartouches>
          </ClipReveal>
        </div>
      </section>

      <section className="dc-sec dc-sec-flush">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('pow-s1-kicker', { defaultValue: 'The train' })}
            heading={t('pow-s1-heading', { defaultValue: 'From the substation to the PDU' })}
            lede={t('pow-s1-lede', {
              defaultValue:
                'Every hall is fed by two independent paths from the utility to the cabinet, and each path is sized to carry the whole load on its own. Concurrent maintainability is the design goal: any component can be taken out for work with the hall still running on the other side.',
            })}
          />
        </div>
      </section>
      <PinnedScene
        className="dc-train-scene"
        label={t('pow-s1-heading', { defaultValue: 'From the substation to the PDU' })}
        aside={(current) => <Train step={current} labels={stations.map((s) => s.label)} />}
        steps={stations.map((s, i) => ({
          id: s.id,
          content: (
            <div className="dc-step">
              <p className="dc-kicker">
                <span className="dc-mono dc-step-n">{String(i + 1).padStart(2, '0')}</span> {s.label}
              </p>
              <p className="dc-body dc-step-lead">{s.body}</p>
            </div>
          ),
        }))}
      />

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('pow-s2-kicker', { defaultValue: 'Efficiency' })}
            heading={t('pow-s2-heading', { defaultValue: 'PUE per campus, worst included' })}
            lede={t('pow-s2-lede', {
              defaultValue:
                'Singapore is the outlier and stays on the list. A tropical hall running 40 kW cabinets on liquid will never post a Dublin number, and hiding it behind a fleet average would misrepresent both.',
            })}
          />
          <ClipReveal shape={LANCET} className="dc-lancet">
            <Rise as="ul" stagger className="dc-meters">
              {ranked.map((c) => (
                <li key={c.id}>
                  <OrganMeter
                    label={`${c.code} · ${names[c.id]}`}
                    value={c.pue.toFixed(2)}
                    ratio={efficiency(c.pue)}
                    tone={c.pue > PUE_TARGET ? 'warning' : 'gilt'}
                  />
                </li>
              ))}
            </Rise>
          </ClipReveal>
          <p className="dc-note">
            {t('pow-s2-note-v2', {
              defaultValue:
                'The bar is total facility power divided by IT load, measured at the utility intake and averaged over the trailing twelve months, plotted against a 1.40 floor. A fuller rank of pipes is a better ratio, and a campus above 1.20 is glazed ruby rather than gilt.',
            })}
          </p>
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap dc-split">
          <SectionHead
            kicker={t('pow-s4-kicker', { defaultValue: 'Afterwards' })}
            heading={t('pow-s4-heading', { defaultValue: 'The heat has somewhere to go' })}
            lede={t('pow-s4-lede', {
              defaultValue:
                'A datacenter converts almost all of its electricity into low-grade heat. Rejecting that to the sky is the default; selling it into a district loop is better, and at Frankfurt it is what happens.',
            })}
          />
          <div>
            <Ledger>
              <LedgerRow term={t('pow-heat-fra', { defaultValue: 'Frankfurt · 42 °C out' })}>
                {t('pow-heat-fra-desc', {
                  defaultValue:
                    'Recovered water leaves FRA-03 into the municipal heating loop at 42 °C, roughly 14 GWh over the last twelve months — about 1,300 homes through a German winter.',
                })}
              </LedgerRow>
              <LedgerRow term={t('pow-heat-water', { defaultValue: 'Water, counted' })}>
                {t('pow-heat-water-desc', {
                  defaultValue:
                    'Fleet WUE is 0.31 L/kWh and Hillsboro is 0.21. Evaporative cooling trades water for electricity, so publishing PUE without WUE tells only the flattering half of that trade.',
                })}
              </LedgerRow>
            </Ledger>
            <p className="dc-note">
              <DcLink to="/rmh-datacenter/cooling" className="dc-link dc-more">
                {t('pow-to-cooling', { defaultValue: 'The three cooling loops, and the thermal window' })}
              </DcLink>{' '}
              <DcLink to="/rmh-datacenter/sustainability" className="dc-link dc-more">
                {t('pow-to-sustainability', { defaultValue: 'Where every campus buys its power' })}
              </DcLink>
            </p>
          </div>
        </div>
      </section>

      <ClosingBand
        kicker={t('pow-cta-kicker', { defaultValue: 'Reporting' })}
        heading={t('pow-cta-heading', { defaultValue: 'Your share of all of this, monthly' })}
        body={t('pow-cta-body', {
          defaultValue:
            'Customers get their own energy, water and carbon attribution against measured load rather than a floor-space ratio — the numbers a sustainability report can actually be built from.',
        })}
      >
        <Cta to="/rmh-datacenter/contact" intent="Sustainability reporting">
          {t('pow-cta-button', { defaultValue: 'Ask for a sample report' })}
        </Cta>
      </ClosingBand>
    </>
  );
}
