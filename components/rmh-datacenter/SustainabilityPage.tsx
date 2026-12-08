/**
 * /rmh-datacenter/sustainability — a short annual report written as a long-read that opens with the number we would
 * rather not print: São Paulo's 0%.
 *
 * Four chapters (supply, heat, water, the three numbers) each own a chart, all read from `lib/datacenter/campuses.ts`:
 * one cell per contracted megawatt coloured and patterned by supply (the cells fill in as the chart scrolls into view, by a scroll-driven CSS animation where supported), Frankfurt's heat export, water per kWh per
 * campus on a rail, and the three limits. On a wide screen with motion the charts sit in a sticky panel that swaps as
 * each chapter passes; otherwise (narrow, reduced motion, no script) each chart sits inline under its chapter, so all
 * four are always visible in order and nothing is hidden. Both placements are plain CSS over the same markup.
 *
 * Fleet figures are weighted by contracted power. Spot grid power counts as zero renewable, and certificates count for
 * nothing, which is why São Paulo reads 0% and why the page says so rather than burying it in a footnote.
 */
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import {
  CAMPUSES,
  FLEET_PUE,
  FLEET_RENEWABLE,
  FLEET_WUE,
  TOTAL_HEAT_EXPORT_GWH,
  TOTAL_MW,
  type PowerSupply,
} from '@/lib/datacenter/campuses';
import { DcLink, PanelHead } from './chrome';
import { useCampusNames } from './useCampusNames';
import { useSupplyLabels } from './campus-copy';

/** What each megawatt cell is: a supply, with the pattern that tells it apart without colour. */
type Cell = PowerSupply | 'grid';
const CELL_ORDER: Cell[] = ['wind-ppa', 'solar-wind-ppa', 'solar-import', 'hydro', 'spot-grid', 'grid'];

/** The estate as 148 cells, one per contracted megawatt, grouped by campus in the order of the campus list. */
function cells(): Cell[] {
  const out: Cell[] = [];
  for (const c of CAMPUSES) {
    const green = Math.round(c.renewable * c.megawatts);
    for (let i = 0; i < c.megawatts; i++)
      out.push(i < green ? c.supply : c.supply === 'solar-import' ? 'grid' : c.supply);
  }
  return out;
}

const COLS = 13;
const PITCH = 30;

function Waffle() {
  const { t } = useTranslation('c-rmh-datacenter');
  const supply = useSupplyLabels();
  const all = cells();
  const counts = new Map<Cell, number>();
  for (const c of all) counts.set(c, (counts.get(c) ?? 0) + 1);
  const rows = Math.ceil(all.length / COLS);
  const label = (k: Cell) =>
    k === 'grid' ? t('sus-cell-grid', { defaultValue: 'Grid power, not contracted green' }) : supply[k];
  return (
    <div className="su-waffle-wrap">
      <svg
        className="su-waffle"
        data-dc-light=""
        style={{ '--dc-step': '8ms' } as CSSProperties}
        viewBox={`0 0 ${COLS * PITCH} ${rows * PITCH}`}
        role="img"
        aria-label={t('sus-waffle-alt', {
          defaultValue:
            '{{n}} cells, one per contracted megawatt, coloured and patterned by where the power comes from.',
          n: all.length,
        })}
      >
        {all.map((k, i) => (
          <rect
            key={i}
            className="su-cell dc-seg"
            data-kind={k}
            style={{ '--i': i } as CSSProperties}
            x={(i % COLS) * PITCH + 2}
            y={Math.floor(i / COLS) * PITCH + 2}
            width={PITCH - 5}
            height={PITCH - 5}
          />
        ))}
      </svg>
      <ul className="su-legend">
        {CELL_ORDER.filter((k) => counts.has(k)).map((k) => (
          <li key={k}>
            <svg viewBox="0 0 22 22" aria-hidden="true">
              <rect className="su-cell" data-kind={k} x="1" y="1" width="20" height="20" />
            </svg>
            <span>
              <b>{counts.get(k)} MW</b> {label(k)}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

function HeatFlow() {
  const { t } = useTranslation('c-rmh-datacenter');
  const homes = 13;
  return (
    <div className="su-heat">
      <p className="su-big">
        {TOTAL_HEAT_EXPORT_GWH} <span>GWh</span>
      </p>
      <svg
        className="su-flow"
        data-dc-light=""
        viewBox="0 0 480 120"
        role="img"
        aria-label={t('sus-flow-alt', {
          defaultValue:
            'Frankfurt’s {{n}} GWh a year, drawn as {{n}} equal bars flowing from the hall into the municipal heating loop at 42 °C.',
          n: TOTAL_HEAT_EXPORT_GWH,
        })}
      >
        <rect className="su-hall" x="2" y="30" width="86" height="60" />
        <text x="45" y="64" textAnchor="middle" className="su-svgt">
          FRA-03
        </text>
        {Array.from({ length: TOTAL_HEAT_EXPORT_GWH }, (_, i) => (
          <rect key={i} className="su-bar dc-seg" style={{ '--i': i } as CSSProperties} x={100 + i * 20} y="42" width="15" height="36" />
        ))}
        <path className="su-arrow" d="M392 60H414M404 50l12 10-12 10" />
        <text x="478" y="64" textAnchor="end" className="su-svgt">
          42 °C
        </text>
        <text x="100" y="26" className="su-svgt su-muted">
          {t('sus-flow-gwh', { defaultValue: 'one bar is 1 GWh' })}
        </text>
        {Array.from({ length: homes }, (_, i) => (
          <path key={i} className="su-home" d={`M${6 + i * 36} 112V100L${16 + i * 36} 91L${26 + i * 36} 100V112Z`} />
        ))}
      </svg>
      <p className="su-cap">
        {t('sus-homes', { defaultValue: 'One roof is about 100 homes. About 1,300 homes through a German winter.' })}
      </p>
    </div>
  );
}

function WueRail() {
  const { t } = useTranslation('c-rmh-datacenter');
  const sorted = [...CAMPUSES].sort((a, b) => a.wue - b.wue);
  const max = 0.6;
  const x = (v: number) => 24 + (v / max) * 432;
  const worst = sorted[sorted.length - 1]!;
  return (
    <div className="su-wue">
      <p className="su-big">
        {FLEET_WUE.toFixed(2)} <span>L/kWh</span>
      </p>
      <svg
        className="su-rail"
        viewBox="0 0 480 190"
        role="img"
        aria-label={t('sus-rail-alt', {
          defaultValue:
            'Water per kWh of IT load, per campus, on a rail from 0 to 0.6 litres. The worst is {{code}} at {{v}}.',
          code: worst.code,
          v: worst.wue.toFixed(2),
        })}
      >
        <path className="su-rail-line" d="M24 95H456" />
        {[0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6].map((v) => (
          <g key={v}>
            <path className="su-rail-tick" d={`M${x(v)} 89V101`} />
            <text className="su-svgt su-muted" x={x(v)} y="124" textAnchor="middle">
              {v.toFixed(1)}
            </text>
          </g>
        ))}
        <path className="su-fleet" d={`M${x(FLEET_WUE)} 62V128`} />
        <text className="su-svgt" x={x(FLEET_WUE)} y="52" textAnchor="middle">
          {t('sus-fleet', { defaultValue: 'fleet' })} {FLEET_WUE.toFixed(2)}
        </text>
        {sorted.map((c, i) => {
          const up = i % 2 === 0;
          const isWorst = c.id === worst.id;
          return (
            <g key={c.id}>
              <circle
                className="su-dot"
                data-worst={isWorst ? 'true' : undefined}
                cx={x(c.wue)}
                cy="95"
                r={isWorst ? 9 : 7}
              />
              <text className="su-svgt su-code" x={x(c.wue)} y={up ? 78 : 152} textAnchor="middle">
                {c.code}
              </text>
              {isWorst ? (
                <text className="su-svgt su-worst" x={x(c.wue)} y={up ? 62 : 172} textAnchor="end">
                  {t('sus-worst', { defaultValue: 'worst' })} {c.wue.toFixed(2)}
                </text>
              ) : null}
            </g>
          );
        })}
      </svg>
    </div>
  );
}

function Three() {
  const { t } = useTranslation('c-rmh-datacenter');
  const sin = CAMPUSES.find((c) => c.id === 'sin-01')!;
  const gru = CAMPUSES.find((c) => c.id === 'gru-01')!;
  return (
    <ol className="su-three">
      <li>
        <p className="su-big">{Math.round(gru.renewable * 100)}%</p>
        <p>
          {t('sus-limit-gru', {
            defaultValue:
              'São Paulo buys spot grid power. Brazil’s grid is mostly hydro, but we did not contract it, so it counts as 0% here.',
          })}
        </p>
      </li>
      <li>
        <p className="su-big">{sin.pue.toFixed(2)}</p>
        <p>
          {t('sus-limit-sin', {
            defaultValue:
              'Singapore is 70% renewable and carries the estate’s worst PUE, 1.28. There is not enough land on the island for more solar, and a tropical hall will not post a Dublin number.',
          })}
        </p>
      </li>
      <li>
        <p className="su-big">0</p>
        <p>
          {t('sus-limit-offsets', {
            defaultValue:
              'No offsets and no unbundled certificates are counted anywhere on this page. A figure that needs one to look good is printed without it.',
          })}
        </p>
      </li>
    </ol>
  );
}

/** A chart in both of its places: inline under its chapter, and in the sticky panel. */
function Charts({ chapter }: { chapter: number }): ReactNode {
  return chapter === 1 ? <Waffle /> : chapter === 2 ? <HeatFlow /> : chapter === 3 ? <WueRail /> : <Three />;
}

export default function SustainabilityPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const supply = useSupplyLabels();
  const renewableMw = CAMPUSES.reduce((n, c) => n + c.renewable * c.megawatts, 0);
  const [active, setActive] = useState(1);
  const chapters = useRef<(HTMLElement | null)[]>([]);

  // Which chapter is passing the middle of the viewport owns the panel's chart.
  useEffect(() => {
    const els = chapters.current.filter(Boolean) as HTMLElement[];
    if (!('IntersectionObserver' in window)) return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (e.isIntersecting) {
            const n = Number((e.target as HTMLElement).dataset.chapter);
            setActive(n);
          }
        }
      },
      { rootMargin: '-40% 0px -55% 0px' },
    );
    els.forEach((el) => io.observe(el));
    return () => {
      io.disconnect();
    };
  }, []);

  const ref = (n: number) => (el: HTMLElement | null) => {
    chapters.current[n] = el;
  };

  return (
    <div className="su-page">
      {/* The cell patterns, defined once and not display:none, so every chart that uses them can find them. */}
      <svg className="su-defs" width="0" height="0" aria-hidden="true" focusable="false">
        <defs>
          <pattern id="su-p-solar" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <rect width="6" height="6" fill="#101214" />
            <rect width="2.6" height="6" fill="#ffb347" />
          </pattern>
          <pattern id="su-p-grid" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <rect width="6" height="6" fill="#101214" />
            <rect width="2" height="6" fill="#a3acb3" />
          </pattern>
          <pattern id="su-p-spot" width="6" height="6" patternUnits="userSpaceOnUse">
            <rect width="6" height="6" fill="#101214" />
            <path d="M0 0L6 6M6 0L0 6" stroke="#a3acb3" strokeWidth="1.4" />
          </pattern>
        </defs>
      </svg>
      <header className="su-open">
        <PanelHead id="sustainability" />
        <p className="dc-label su-kicker su-kicker-q">{t('sus-open-kicker', { defaultValue: 'The number we would rather not print' })}</p>
        <p className="su-zero" aria-hidden="true">
          0%
        </p>
        <p className="su-open-line">
          {t('sus-open-line', {
            defaultValue: 'That is the renewable share of São Paulo’s power. The other two are in chapter four.',
          })}
        </p>
        <h1 className="su-h1">
          {t('sus-title', { defaultValue: 'Power we can name, heat that goes somewhere, water we count.' })}
        </h1>
        <p className="su-lede">
          {t('sus-lede', {
            defaultValue:
              'A datacenter’s footprint is mostly the electricity it buys and the water it evaporates. We publish both per campus, weighted by load, with the campus that flatters us least on the same page as the one that flatters us most.',
          })}
        </p>
        <dl className="su-fleet-figs">
          <div>
            <dt>{t('pow-stat-renew', { defaultValue: 'Renewable' })}</dt>
            <dd>{Math.round(FLEET_RENEWABLE * 100)}%</dd>
            <dd className="su-note">
              {t('pow-stat-renew-desc', { defaultValue: 'On PPAs, not unbundled certificates' })}
            </dd>
          </div>
          <div>
            <dt>{t('pow-stat-pue', { defaultValue: 'Fleet PUE' })}</dt>
            <dd>{FLEET_PUE.toFixed(2)}</dd>
            <dd className="su-note">
              {t('pow-stat-pue-desc', { defaultValue: 'Trailing twelve months, weighted by load' })}
            </dd>
          </div>
          <div>
            <dt>{t('pow-stat-wue', { defaultValue: 'Fleet WUE' })}</dt>
            <dd>{FLEET_WUE.toFixed(2)}</dd>
            <dd className="su-note">
              {t('pow-stat-wue-desc', { defaultValue: 'Litres of water per kWh of IT load' })}
            </dd>
          </div>
          <div>
            <dt>{t('pow-stat-heat', { defaultValue: 'Heat exported' })}</dt>
            <dd>{TOTAL_HEAT_EXPORT_GWH} GWh</dd>
            <dd className="su-note">
              {t('pow-stat-heat-desc', { defaultValue: 'Into district heating, last twelve months' })}
            </dd>
          </div>
        </dl>
      </header>

      <div className="su-grid">
        <div className="su-text">
          <section className="su-chapter" data-chapter="1" ref={ref(0)} aria-labelledby="su-c1">
            <p className="dc-label su-no">{t('sus-ch-1', { defaultValue: 'Chapter one' })}</p>
            <h2 id="su-c1" className="su-h2">
              {t('sus-supply-heading', { defaultValue: 'Where each campus buys its electricity' })}
            </h2>
            <p className="su-quote">
              {t('sus-supply-lede', {
                defaultValue:
                  '{{renewable}} of {{total}} contracted megawatts are bought on renewable power purchase agreements or a utility’s own hydro. The rest is grid power, and it is reported as grid power.',
                renewable: Math.round(renewableMw),
                total: TOTAL_MW,
              })}
            </p>
            <div className="su-inline">
              <Charts chapter={1} />
            </div>
            <div className="su-table-wrap">
              <table className="su-table">
                <caption>{t('sus-table-caption', { defaultValue: 'Power sourcing per campus' })}</caption>
                <thead>
                  <tr>
                    <th scope="col">{t('cool-th-campus', { defaultValue: 'Campus' })}</th>
                    <th scope="col">{t('campus-supply', { defaultValue: 'Power supply' })}</th>
                    <th scope="col" className="is-num">
                      {t('sus-th-mw', { defaultValue: 'MW' })}
                    </th>
                    <th scope="col" className="is-num">
                      {t('campus-renewable', { defaultValue: 'Renewable share' })}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {CAMPUSES.map((c) => (
                    <tr key={c.id}>
                      <th scope="row">
                        <DcLink to={`/rmh-datacenter/facilities/${c.id}`} className="su-link">
                          <span className="su-mono">{c.code}</span> {names[c.id]}
                        </DcLink>
                      </th>
                      <td>{supply[c.supply]}</td>
                      <td className="is-num">{c.megawatts}</td>
                      <td className="is-num">{Math.round(c.renewable * 100)}%</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>

          <section className="su-chapter" data-chapter="2" ref={ref(1)} aria-labelledby="su-c2">
            <p className="dc-label su-no">{t('sus-ch-2', { defaultValue: 'Chapter two' })}</p>
            <h2 id="su-c2" className="su-h2">
              {t('pow-s4-heading', { defaultValue: 'The heat has somewhere to go' })}
            </h2>
            <p className="su-quote">
              {t('pow-s4-lede', {
                defaultValue:
                  'A datacenter converts almost all of its electricity into low-grade heat. Rejecting that to the sky is the default; selling it into a district loop is better, and at Frankfurt it is what happens.',
              })}
            </p>
            <div className="su-inline">
              <Charts chapter={2} />
            </div>
            <h3 className="su-h3">{t('pow-heat-fra', { defaultValue: 'Frankfurt · 42 °C out' })}</h3>
            <p className="su-p">
              {t('pow-heat-fra-desc', {
                defaultValue:
                  'Recovered water leaves FRA-03 into the municipal heating loop at 42 °C, roughly 14 GWh over the last twelve months — about 1,300 homes through a German winter.',
              })}
            </p>
          </section>

          <section className="su-chapter" data-chapter="3" ref={ref(2)} aria-labelledby="su-c3">
            <p className="dc-label su-no">{t('sus-ch-3', { defaultValue: 'Chapter three' })}</p>
            <h2 id="su-c3" className="su-h2">
              {t('pow-heat-water', { defaultValue: 'Water, counted' })}
            </h2>
            <p className="su-quote">
              {t('pow-heat-water-desc', {
                defaultValue:
                  'Fleet WUE is 0.31 L/kWh and Hillsboro is 0.21. Evaporative cooling trades water for electricity, so publishing PUE without WUE tells only the flattering half of that trade.',
              })}
            </p>
            <div className="su-inline">
              <Charts chapter={3} />
            </div>
            <h3 className="su-h3">{t('sus-gen-term', { defaultValue: 'Generators' })}</h3>
            <p className="su-p">
              {t('sus-gen-desc', {
                defaultValue:
                  'Diesel plant is run monthly under load and twice a year at full output, which is real fuel burnt for a real reason. Those hours are in the carbon figure each customer receives, not left out of it.',
              })}
            </p>
          </section>

          <section className="su-chapter" data-chapter="4" ref={ref(3)} aria-labelledby="su-c4">
            <p className="dc-label su-no">{t('sus-ch-4', { defaultValue: 'Chapter four' })}</p>
            <h2 id="su-c4" className="su-h2">
              {t('sus-limits-heading', { defaultValue: 'The three numbers we would rather not print' })}
            </h2>
            <p className="su-quote">{t('sus-limits-kicker', { defaultValue: 'What we do not claim' })}</p>
            <div className="su-inline">
              <Charts chapter={4} />
            </div>
          </section>
        </div>

        <aside
          className="su-panel"
          aria-label={t('sus-panel', { defaultValue: 'Chart for the chapter you are reading' })}
        >
          {[1, 2, 3, 4].map((n) => (
            <figure key={n} className="su-chart" data-active={active === n ? 'true' : 'false'}>
              <Charts chapter={n} />
            </figure>
          ))}
        </aside>
      </div>

      <footer className="su-cta">
        <p className="dc-label su-kicker">{t('pow-cta-kicker', { defaultValue: 'Reporting' })}</p>
        <h2 className="su-cta-h">{t('pow-cta-heading', { defaultValue: 'Your share of all of this, monthly' })}</h2>
        <p className="su-lede">
          {t('pow-cta-body', {
            defaultValue:
              'Customers get their own energy, water and carbon attribution against measured load rather than a floor-space ratio — the numbers a sustainability report can actually be built from.',
          })}
        </p>
        <div className="su-cta-row">
          <DcLink to="/rmh-datacenter/contact" intent="Sustainability reporting" className="su-btn">
            {t('pow-cta-button', { defaultValue: 'Ask for a sample report' })}
          </DcLink>
          <DcLink to="/rmh-datacenter/cooling" className="su-link-u">
            {t('sus-to-cooling', { defaultValue: 'How each hall is cooled' })}
          </DcLink>
        </div>
      </footer>
    </div>
  );
}
