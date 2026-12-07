/**
 * /rmh-datacenter/facilities/<id> — one campus as a site-survey dossier: the hall as an object you can turn, beside the
 * file about it. Everything is read from the checked-in tables: figures from `lib/datacenter/campuses.ts`, latency from
 * `lib/datacenter/network.ts` (the matrix the Network page prints), words from `campus-copy.ts`. The campus's accent,
 * the width of its code, the lit share of its cabinets, its fibre count and its cooling motif all come from its row, so
 * no two campuses are the same page. The route validates the slug and remounts the page per campus (`key`).
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { CAMPUSES, PUE_TARGET, campusById, type CoolingDesign } from '@/lib/datacenter/campuses';
import type { CampusId } from '@/lib/datacenter/campus-ids';
import { rtt } from '@/lib/datacenter/network';
import {
  PUE_BEST,
  PUE_WORST,
  TARGET_FRACTION,
  accentVar,
  codeStretch,
  pueFraction,
  rackLayout,
} from '@/lib/datacenter/campus-model';
import { DcLink } from './chrome';
import { useCampusNames } from './useCampusNames';
import { useCampusCopy, useCoolingLabels, useSupplyLabels } from './campus-copy';
import { HallModel } from './campus/HallModel';

/** The accent as the model's colour: the effect cannot read a CSS variable, so the hex is repeated from theme.css. */
const ACCENT_HEX: Record<string, string> = {
  ash: '#6fb3ff',
  dub: '#5fe0a0',
  sin: '#ff8f6b',
  fra: '#ffd166',
  pdx: '#7be0e0',
  gru: '#e08bd0',
};

/** A 160px drawing of how this campus is cooled. */
function CoolingMotif({ kind }: { kind: CoolingDesign }) {
  const s = {
    fill: 'none',
    stroke: 'currentColor',
    strokeWidth: 2,
    strokeLinecap: 'round' as const,
    strokeLinejoin: 'round' as const,
  };
  return (
    <svg className="cm-motif" viewBox="0 0 160 160" aria-hidden="true">
      {kind === 'rdhx' && (
        <g {...s}>
          <rect x="40" y="16" width="80" height="128" />
          {[0, 1, 2, 3, 4, 5, 6, 7].map((i) => (
            <line key={i} x1="48" x2="112" y1={28 + i * 15} y2={28 + i * 15} />
          ))}
          <path d="M132 40v80M132 120l-8-10M132 120l8-10" />
        </g>
      )}
      {kind === 'free' && (
        <g {...s}>
          {[36, 80, 124].map((y) => (
            <g key={y}>
              <path d={`M12 ${y}H140M140 ${y}l-12-9M140 ${y}l-12 9`} />
            </g>
          ))}
          <rect x="62" y="20" width="36" height="120" />
        </g>
      )}
      {kind === 'dlc' && (
        <g {...s}>
          <path d="M20 40H140M20 120H140" />
          {[44, 76, 108].map((x) => (
            <g key={x}>
              <path d={`M${x} 40V120`} />
              <rect x={x - 8} y="68" width="16" height="24" />
            </g>
          ))}
        </g>
      )}
      {kind === 'adiabatic' && (
        <g fill="currentColor" stroke="none">
          {Array.from({ length: 28 }, (_, i) => (
            <circle
              key={i}
              cx={22 + (i % 7) * 19}
              cy={28 + Math.floor(i / 7) * 30 + (i % 2) * 8}
              r={i % 3 === 0 ? 4 : 2.5}
            />
          ))}
        </g>
      )}
      {kind === 'evaporative' && (
        <g {...s}>
          {[40, 70, 100, 130].map((y) => (
            <path key={y} d={`M10 ${y}q15-18 30 0t30 0t30 0t30 0t30 0`} />
          ))}
        </g>
      )}
      {kind === 'chilled' && (
        <g {...s}>
          <rect x="24" y="30" width="112" height="100" rx="40" />
          <path d="M80 30l-10-8M80 30l-10 8" />
          <circle cx="80" cy="80" r="14" />
        </g>
      )}
    </svg>
  );
}

/** The PUE on a half dial from 1.00 to the 1.40 floor, with the 1.20 target ticked. */
function PueDial({ pue, label, target }: { pue: number; label: string; target: string }) {
  const R = 78;
  const at = (f: number, r = R): [number, number] => {
    const a = Math.PI * (1 - f);
    return [100 + Math.cos(a) * r, 100 - Math.sin(a) * r];
  };
  const f = pueFraction(pue);
  const [nx, ny] = at(f, R - 10);
  const [t0x, t0y] = at(TARGET_FRACTION, R - 14);
  const [t1x, t1y] = at(TARGET_FRACTION, R + 8);
  const [sx, sy] = at(0);
  const [ex, ey] = at(1);
  const [px, py] = at(f);
  return (
    <figure className="cm-dial">
      <svg viewBox="0 0 200 120" role="img" aria-label={`${label} ${pue.toFixed(2)}`}>
        <path d={`M${sx} ${sy}A${R} ${R} 0 0 1 ${ex} ${ey}`} className="cm-dial-track" />
        <path d={`M${sx} ${sy}A${R} ${R} 0 0 1 ${px} ${py}`} className="cm-dial-fill" />
        <line x1={t0x} y1={t0y} x2={t1x} y2={t1y} className="cm-dial-tick" />
        <line x1="100" y1="100" x2={nx} y2={ny} className="cm-dial-needle" />
        <circle cx="100" cy="100" r="4" className="cm-dial-hub" />
        <text x={sx} y="116" textAnchor="middle" className="cm-dial-n">
          {PUE_BEST.toFixed(2)}
        </text>
        <text x={ex} y="116" textAnchor="middle" className="cm-dial-n">
          {PUE_WORST.toFixed(2)}
        </text>
        <text x={(t0x + t1x) / 2} y={t1y - 6} textAnchor="middle" className="cm-dial-n">
          {PUE_TARGET.toFixed(2)}
        </text>
      </svg>
      <figcaption>
        <span className="cm-dial-v">{pue.toFixed(2)}</span> {label} <span className="cm-dial-t">{target}</span>
      </figcaption>
    </figure>
  );
}

function Meter({ label, value, ratio, flag }: { label: string; value: string; ratio: number; flag?: boolean }) {
  return (
    <div className="cm-meter" data-flag={flag ? 'true' : undefined}>
      <div className="cm-meter-row">
        <span>{label}</span>
        <span className="cm-mono">{value}</span>
      </div>
      <div className="cm-meter-track" aria-hidden="true">
        <span style={{ inlineSize: `${Math.max(0, Math.min(1, ratio)) * 100}%` }} />
      </div>
    </div>
  );
}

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
  const layout = rackLayout(c);
  const hallLabel = t('fac-hall-label', {
    defaultValue: '{{code}}: a hall {{length}} m long, {{width}} m across and {{height}} m to the roof.',
    code: c.code,
    length: c.hall.length,
    width: c.hall.width,
    height: c.hall.height,
  });
  const style = { '--dcp-accent': accentVar(id) } as CSSProperties;
  const stretch = codeStretch(c.hall);
  const codeStyle = { fontStretch: `${stretch}%`, '--cm-s': stretch / 100 } as CSSProperties;

  return (
    <div className="cm-page" style={style}>
      <div className="cm-left">
        <div className="cm-left-in">
          <HallModel c={c} accent={ACCENT_HEX[id.slice(0, 3)]!} label={hallLabel} />
          <p className="cm-readout cm-mono">
            {t('campus-readout', {
              defaultValue: '{{lit}} of {{total}} cabinets lit, {{pct}}% committed · {{carriers}} fibre entries',
              lit: layout.lit,
              total: layout.total,
              pct: Math.round(c.committed * 100),
              carriers: c.carriers,
            })}
          </p>
          <PueDial
            pue={c.pue}
            label={t('spec-pue', { defaultValue: 'PUE (TTM)' })}
            target={
              c.pue > PUE_TARGET
                ? t('campus-pue-over', { defaultValue: 'Above the 1.20 target, and published anyway' })
                : t('campus-pue-under', { defaultValue: 'Inside the 1.20 target' })
            }
          />
        </div>
      </div>

      <div className="cm-right">
        <header className="cm-head">
          <p className="cm-kicker">
            <DcLink to="/rmh-datacenter/facilities" className="cm-link">
              {t('fac-title', { defaultValue: 'Facilities' })}
            </DcLink>{' '}
            · {c.region}
          </p>
          <h1 className="cm-code" style={codeStyle}>
            {c.code}
          </h1>
          <p className="cm-name">{names[id]}</p>
          <p className="cm-lede">{copy[id].desc}</p>
          <dl className="cm-stats">
            <div>
              <dt>{t('fac-stat-power', { defaultValue: 'Contracted' })}</dt>
              <dd>{c.megawatts} MW</dd>
            </div>
            <div>
              <dt>{t('fac-stat-halls', { defaultValue: 'Halls' })}</dt>
              <dd>{c.halls}</dd>
            </div>
            <div>
              <dt>{t('spec-pue', { defaultValue: 'PUE (TTM)' })}</dt>
              <dd>{c.pue.toFixed(2)}</dd>
            </div>
            <div>
              <dt>{t('campus-stat-carriers', { defaultValue: 'Carriers' })}</dt>
              <dd>{c.carriers}</dd>
            </div>
          </dl>
        </header>

        <section className="cm-sec" aria-labelledby="cm-s1">
          <h2 id="cm-s1" className="cm-h2">
            <span className="cm-n">1</span> {t('campus-d1', { defaultValue: 'Floor' })}
          </h2>
          <p className="cm-body">{copy[id].floor}</p>
          <dl className="cm-spec">
            <div>
              <dt>{t('campus-opened', { defaultValue: 'Opened' })}</dt>
              <dd className="cm-mono">{c.opened}</dd>
            </div>
            <div>
              <dt>{t('spec-tier', { defaultValue: 'Design standard' })}</dt>
              <dd>{c.tier}</dd>
            </div>
            <div>
              <dt>{t('campus-landbank', { defaultValue: 'Land banked' })}</dt>
              <dd className="cm-mono">{c.landBankMw} MW</dd>
            </div>
            <div>
              <dt>{t('spec-certs', { defaultValue: 'Attestations' })}</dt>
              <dd>{c.certs}</dd>
            </div>
            <div>
              <dt>{t('spec-access', { defaultValue: 'Access' })}</dt>
              <dd>
                {t('spec-access-value', {
                  defaultValue: 'Five layers, mantrap, biometric at the cage, escorted remote hands 24/7',
                })}
              </dd>
            </div>
          </dl>
          <Meter
            label={t('spec-capacity', { defaultValue: 'Committed capacity' })}
            value={`${Math.round(c.committed * 100)}%`}
            ratio={c.committed}
          />
        </section>

        <section className="cm-sec" aria-labelledby="cm-s2">
          <h2 id="cm-s2" className="cm-h2">
            <span className="cm-n">2</span> {t('campus-d2', { defaultValue: 'Power' })}
          </h2>
          <dl className="cm-spec">
            <div>
              <dt>{t('campus-supply', { defaultValue: 'Power supply' })}</dt>
              <dd>
                {c.renewable === 0 ? (
                  <span className="cm-grid-badge">
                    {supply[c.supply]} · {t('campus-grid-badge', { defaultValue: 'not renewable' })}
                  </span>
                ) : (
                  supply[c.supply]
                )}
              </dd>
            </div>
            <div>
              <dt>{t('campus-wue', { defaultValue: 'WUE (TTM)' })}</dt>
              <dd className="cm-mono">{c.wue.toFixed(2)} L/kWh</dd>
            </div>
          </dl>
          <Meter
            label={t('campus-renewable', { defaultValue: 'Renewable share' })}
            value={`${Math.round(c.renewable * 100)}%`}
            ratio={c.renewable}
            flag={c.renewable === 0}
          />
          <Meter
            label={t('campus-efficiency', { defaultValue: 'Efficiency against a 1.40 floor' })}
            value={c.pue.toFixed(2)}
            ratio={(PUE_WORST - c.pue) / (PUE_WORST - PUE_BEST)}
            flag={c.pue > PUE_TARGET}
          />
          {c.heatExportGwh > 0 && (
            <p className="cm-heat">
              <svg viewBox="0 0 48 24" aria-hidden="true">
                <path d="M2 12H40M40 12l-9-8M40 12l-9 8" />
              </svg>
              {t('campus-heat-export', {
                defaultValue: '{{gwh}} GWh of heat exported into the district loop last year',
                gwh: c.heatExportGwh,
              })}
            </p>
          )}
        </section>

        <section className="cm-sec" aria-labelledby="cm-s3">
          <h2 id="cm-s3" className="cm-h2">
            <span className="cm-n">3</span> {t('spec-cooling', { defaultValue: 'Cooling' })}
          </h2>
          <div className="cm-cool">
            <CoolingMotif kind={c.cooling} />
            <div>
              <p className="cm-cool-name">{cooling[c.cooling]}</p>
              <p className="cm-body">{copy[id].cooling}</p>
            </div>
          </div>
        </section>

        <section className="cm-sec" aria-labelledby="cm-s4">
          <h2 id="cm-s4" className="cm-h2">
            <span className="cm-n">4</span> {t('campus-d4', { defaultValue: 'Carriers' })}
          </h2>
          <p className="cm-body">
            {t('campus-carriers-line', {
              defaultValue: '{{n}} carriers bring fibre into the meet-me room. The model shows one line for each.',
              n: c.carriers,
            })}
          </p>
        </section>

        <section className="cm-sec" aria-labelledby="cm-s5">
          <h2 id="cm-s5" className="cm-h2">
            <span className="cm-n">5</span> {t('net-s1-kicker', { defaultValue: 'Latency' })}
          </h2>
          <p className="cm-body">
            {t('campus-latency-lede', {
              defaultValue: 'Median round trip over the backbone, from the 90-day sample on the Network page.',
            })}
          </p>
          <ol className="cm-latency">
            {latency.map(({ campus, ms }) => (
              <li key={campus.id} style={{ '--cm-c': accentVar(campus.id) } as CSSProperties}>
                <DcLink to={`/rmh-datacenter/facilities/${campus.id}`} className="cm-lat-row">
                  <span className="cm-mono cm-lat-code">{campus.code}</span>
                  <span className="cm-lat-name">{names[campus.id]}</span>
                  <span className="cm-lat-bar" aria-hidden="true">
                    <span style={{ inlineSize: `${Math.min(100, (ms / 330) * 100)}%` }} />
                  </span>
                  <span className="cm-mono cm-lat-ms">{t('campus-ms', { defaultValue: '{{ms}} ms', ms })}</span>
                </DcLink>
              </li>
            ))}
          </ol>
        </section>

        <nav className="cm-pager" aria-label={t('campus-pager-label', { defaultValue: 'Other campuses' })}>
          <DcLink to={`/rmh-datacenter/facilities/${prev.id}`} className="cm-pager-link">
            <span className="cm-kicker">{t('campus-prev', { defaultValue: 'Previous campus' })}</span>
            <span className="cm-pager-name">{names[prev.id]}</span>
          </DcLink>
          <DcLink to={`/rmh-datacenter/facilities/${next.id}`} className="cm-pager-link is-next">
            <span className="cm-kicker">{t('campus-next', { defaultValue: 'Next campus' })}</span>
            <span className="cm-pager-name">{names[next.id]}</span>
          </DcLink>
        </nav>

        <section className="cm-cta" aria-labelledby="cm-cta-h">
          <h2 id="cm-cta-h" className="cm-h2">
            {t('campus-cta-heading', { defaultValue: 'Walk {{name}} before you sign for it', name: names[id] })}
          </h2>
          <p className="cm-body">
            {t('fac-cta-body', {
              defaultValue:
                'Tours run on weekday mornings at every campus, escorted by the engineer who runs that floor rather than by a salesperson.',
            })}
          </p>
          <div className="cm-actions">
            <DcLink to="/rmh-datacenter/contact" intent="Site tour" className="cm-btn-link is-solid">
              {t('book-a-tour', { defaultValue: 'Book a tour' })}
            </DcLink>
            <DcLink to="/rmh-datacenter/contact" className="cm-btn-link">
              {t('request-capacity', { defaultValue: 'Request capacity' })}
            </DcLink>
          </div>
        </section>
      </div>
    </div>
  );
}
