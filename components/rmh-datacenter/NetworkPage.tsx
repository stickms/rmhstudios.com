/**
 * /rmh-datacenter/network — the backbone drawn as a transit diagram, with a trip planner for the ride time between
 * any two campuses.
 *
 * Everything on the plate is read from `lib/datacenter/network.ts`: the stations are the six campuses, the five
 * coloured lines are the trunk links (the minimum spanning tree of the fifteen measured round trips, so the diagram
 * draws the five shortest ways to join the estate), and a trip is the quickest path over all fifteen pairs
 * (`network-route.ts`). Where relaying through a third campus beats the direct pair, the planner says so: Dublin to
 * Singapore is three milliseconds quicker through Frankfurt. The stations are placed near their real positions and
 * pulled onto 45-degree lines; a faint land outline sits under them for orientation only.
 *
 * The full matrix stays in the page as a real table, collapsed under "Read it as a table". Choosing a station on the
 * plate, or either select, sets the trip; nothing moves at rest, and the route draws in over 400 ms (instantly under
 * reduced motion).
 */
import { useId, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { CAMPUSES } from '@/lib/datacenter/campuses';
import { LAND_PATH } from '@/lib/datacenter/network-land';
import { BACKBONE_GBPS, EXCHANGES, PEERS, SCRUB_TBPS, TRANSIT_PROVIDERS, rtt } from '@/lib/datacenter/network';
import { bestRoute, trunks, type Route } from '@/lib/datacenter/network-route';
import { DcLink } from './chrome';
import { useCampusNames } from './useCampusNames';

type Pt = readonly [number, number];

interface Layout {
  viewBox: string;
  station: Record<string, Pt>;
  /** Drawn path of each trunk, bends included, keyed by its two codes in alphabetical order. */
  trunk: Record<string, Pt[]>;
  /** Where the line's label sits on its trunk. */
  label: Record<string, Pt>;
  /** Where each station's name sits: anchor and offset from the station. */
  name: Record<string, { dx: number; dy: number; anchor: 'start' | 'middle' | 'end' }>;
}

/**
 * Two drawings of one network: stations near their real places, pulled onto a 45-degree grid. `wide` is the landscape
 * plate (viewBox 0 50 1000 370); `tall` is composed for a phone (viewBox 0 0 400 560), where the same five lines run
 * top to bottom so the names stay readable at that width.
 */
const S = {
  wide: {
    'PDX-01': [120, 200],
    'ASH-01': [320, 200],
    'DUB-02': [520, 120],
    'FRA-03': [680, 120],
    'GRU-01': [390, 360],
    'SIN-01': [900, 280],
  },
  tall: {
    'PDX-01': [50, 330],
    'ASH-01': [180, 330],
    'DUB-02': [260, 160],
    'FRA-03': [260, 40],
    'GRU-01': [230, 510],
    'SIN-01': [320, 430],
  },
} satisfies Record<string, Record<string, Pt>>;

const LAYOUTS: Record<'wide' | 'tall', Layout> = {
  wide: {
    viewBox: '0 50 1000 370',
    station: S.wide,
    trunk: {
      'ASH-01|PDX-01': [S.wide['ASH-01'], S.wide['PDX-01']],
      'ASH-01|DUB-02': [S.wide['ASH-01'], [400, 120], S.wide['DUB-02']],
      'DUB-02|FRA-03': [S.wide['DUB-02'], S.wide['FRA-03']],
      'FRA-03|SIN-01': [S.wide['FRA-03'], [740, 120], S.wide['SIN-01']],
      'ASH-01|GRU-01': [S.wide['ASH-01'], [320, 290], S.wide['GRU-01']],
    },
    label: {
      'ASH-01|PDX-01': [220, 200],
      'ASH-01|DUB-02': [462, 120],
      'DUB-02|FRA-03': [600, 120],
      'FRA-03|SIN-01': [820, 200],
      'ASH-01|GRU-01': [320, 248],
    },
    name: {
      'PDX-01': { dx: 0, dy: 56, anchor: 'middle' },
      'ASH-01': { dx: -22, dy: -42, anchor: 'end' },
      'DUB-02': { dx: 0, dy: -42, anchor: 'middle' },
      'FRA-03': { dx: 0, dy: -42, anchor: 'middle' },
      'GRU-01': { dx: 26, dy: 4, anchor: 'start' },
      'SIN-01': { dx: 0, dy: 52, anchor: 'middle' },
    },
  },
  tall: {
    viewBox: '0 0 400 560',
    station: S.tall,
    trunk: {
      'ASH-01|PDX-01': [S.tall['ASH-01'], S.tall['PDX-01']],
      'ASH-01|DUB-02': [S.tall['ASH-01'], [180, 240], S.tall['DUB-02']],
      'DUB-02|FRA-03': [S.tall['DUB-02'], S.tall['FRA-03']],
      'FRA-03|SIN-01': [S.tall['FRA-03'], [320, 100], S.tall['SIN-01']],
      'ASH-01|GRU-01': [S.tall['ASH-01'], [180, 460], S.tall['GRU-01']],
    },
    label: {
      'ASH-01|PDX-01': [115, 330],
      'ASH-01|DUB-02': [180, 285],
      'DUB-02|FRA-03': [260, 100],
      'FRA-03|SIN-01': [320, 270],
      'ASH-01|GRU-01': [180, 385],
    },
    name: {
      'PDX-01': { dx: -22, dy: -46, anchor: 'start' },
      'ASH-01': { dx: 24, dy: -4, anchor: 'start' },
      'DUB-02': { dx: -22, dy: -14, anchor: 'end' },
      'FRA-03': { dx: -24, dy: 8, anchor: 'end' },
      'GRU-01': { dx: -26, dy: 8, anchor: 'end' },
      'SIN-01': { dx: 0, dy: 46, anchor: 'middle' },
    },
  },
};

/** Line letters, colours (the dark campus codes of each line's far campus) and the graphite centre marking that tells lines apart without colour. */
const LINES = [
  { id: 'A', key: 'ASH-01|PDX-01', color: '#7be0e0', mark: '' },
  { id: 'B', key: 'ASH-01|DUB-02', color: '#5fe0a0', mark: 'dash' },
  { id: 'C', key: 'DUB-02|FRA-03', color: '#ffd166', mark: 'dot' },
  { id: 'D', key: 'FRA-03|SIN-01', color: '#ff8f6b', mark: 'dash' },
  { id: 'E', key: 'ASH-01|GRU-01', color: '#e08bd0', mark: 'dot' },
] as const;

const keyOf = (a: string, b: string) => [a, b].sort().join('|');

/** Octilinear path between two stations that share no trunk: the diagonal first, then straight on. */
function express(L: Layout, a: string, b: string): Pt[] {
  const p = L.station[a]!;
  const q = L.station[b]!;
  const dx = q[0] - p[0];
  const dy = q[1] - p[1];
  const d = Math.min(Math.abs(dx), Math.abs(dy));
  const mid: Pt = [p[0] + Math.sign(dx) * d, p[1] + Math.sign(dy) * d];
  return [p, mid, q];
}

/** The path to draw for one hop of a route. */
function hopPath(L: Layout, a: string, b: string): Pt[] {
  const trunk = L.trunk[keyOf(a, b)];
  if (trunk) return trunk[0] === L.station[a] ? trunk : [...trunk].reverse();
  return express(L, a, b);
}

const d = (pts: readonly Pt[]) => `M${pts.map((p) => p.join(' ')).join('L')}`;

interface DiagramProps {
  layout: 'wide' | 'tall';
  from: string;
  to: string;
  route: Route | null;
  sites: { code: string }[];
  city: (code: string) => string;
  label: string;
  pick: (code: string) => void;
}

/** One drawing of the network; the page renders `wide` and `tall` and the stylesheet shows the one that fits. */
function Diagram({ layout, from, to, route, sites, city, label, pick }: DiagramProps) {
  const L = LAYOUTS[layout];
  const hops = route ? route.path.slice(1).map((c, i) => [route.path[i]!, c] as const) : [];
  const onRoute = new Set(route?.path ?? []);
  const onKey = (code: string) => (e: KeyboardEvent) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      pick(code);
    }
  };
  return (
    <svg className="nw-svg" data-layout={layout} viewBox={L.viewBox} role="group" aria-label={label}>
      {layout === 'wide' ? <path className="nw-land" d={LAND_PATH} aria-hidden="true" /> : null}
      <g className="nw-lines" data-dim={route ? 'true' : undefined}>
        {LINES.map((l) => (
          <g key={l.id}>
            <path className="nw-line" d={d(L.trunk[l.key]!)} stroke={l.color} />
            {l.mark ? <path className="nw-line-mark" data-mark={l.mark} d={d(L.trunk[l.key]!)} /> : null}
          </g>
        ))}
      </g>
      {route ? (
        <g className="nw-route" key={`${from}-${to}`} aria-hidden="true">
          {hops.map(([a, b]) => (
            <g key={`${a}${b}`}>
              <path className="nw-route-case" d={d(hopPath(L, a, b))} pathLength={1} />
              <path className="nw-route-line" d={d(hopPath(L, a, b))} pathLength={1} />
            </g>
          ))}
        </g>
      ) : null}
      <g className="nw-tags" aria-hidden="true">
        {LINES.map((l) => {
          const at = L.label[l.key]!;
          const [ca, cb] = l.key.split('|') as [string, string];
          return (
            <g key={l.id} transform={`translate(${at[0]} ${at[1]})`}>
              <rect className="nw-tag-box" x="-44" y="-17" width="88" height="34" stroke={l.color} />
              <text className="nw-tag-id" x="-30" y="6">
                {l.id}
              </text>
              <text className="nw-tag-ms" x="34" y="6" textAnchor="end">
                {rtt(ca, cb)}
              </text>
            </g>
          );
        })}
      </g>
      {sites.map((s) => {
        const p = L.station[s.code]!;
        const n = L.name[s.code]!;
        const pressed = s.code === from || s.code === to;
        return (
          <g
            key={s.code}
            className="nw-station"
            data-on={onRoute.has(s.code) ? 'true' : undefined}
            role="button"
            tabIndex={0}
            aria-pressed={pressed}
            aria-label={`${s.code} ${city(s.code)}`}
            onClick={() => pick(s.code)}
            onKeyDown={onKey(s.code)}
          >
            <circle className="nw-hit" cx={p[0]} cy={p[1]} r="30" />
            <circle className="nw-dot" cx={p[0]} cy={p[1]} r="12" />
            {pressed ? <circle className="nw-dot-in" cx={p[0]} cy={p[1]} r="5" /> : null}
            <text className="nw-name" x={p[0] + n.dx} y={p[1] + n.dy} textAnchor={n.anchor}>
              {city(s.code)}
            </text>
            <text className="nw-code" x={p[0] + n.dx} y={p[1] + n.dy + 21} textAnchor={n.anchor}>
              {s.code}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

export default function NetworkPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const fromId = useId();
  const toId = useId();
  const [from, setFrom] = useState<string>('');
  const [to, setTo] = useState<string>('');
  const sites = CAMPUSES.map((c) => ({ code: c.code, id: c.id }));
  const city = (code: string) => {
    const c = CAMPUSES.find((x) => x.code === code);
    return c ? names[c.id].split(/[,،]/)[0]!.trim() : code;
  };
  const route = from && to && from !== to ? bestRoute(from, to) : null;
  const trunkList = trunks();
  const hereList = from
    ? sites
        .filter((s) => s.code !== from)
        .map((s) => ({ code: s.code, r: bestRoute(from, s.code) }))
        .sort((x, y) => x.r.ms - y.r.ms)
    : [];

  const pick = (code: string) => {
    if (!from || (from && to)) {
      setFrom(code);
      setTo('');
    } else if (code === from) setFrom('');
    else setTo(code);
  };
  const summary = route
    ? route.relayed
      ? t('net-trip-via', {
          defaultValue: '{{a}} to {{b}}: {{ms}} ms through {{via}}. The direct pair is {{direct}} ms.',
          a: from,
          b: to,
          ms: route.ms,
          via: route.path.slice(1, -1).join(', '),
          direct: route.direct,
        })
      : t('net-trip-direct', { defaultValue: '{{a}} to {{b}}: {{ms}} ms, direct.', a: from, b: to, ms: route.ms })
    : from
      ? t('net-trip-pick-to', { defaultValue: 'From {{a}}. Choose where to.', a: from })
      : t('net-trip-pick', { defaultValue: 'Choose two stations on the diagram, or use the lists.' });

  return (
    <div className="nw-page">
      <header className="nw-head">
        <p className="nw-kicker">{t('net-title', { defaultValue: 'Network' })}</p>
        <h1 className="nw-h1">
          {t('net-description', {
            defaultValue: 'One autonomous system across six campuses, and the latency between them.',
          })}
        </h1>
        <p className="nw-lede">
          {t('net-lede', {
            defaultValue:
              'The campuses are not six unrelated facilities that happen to share a logo. They sit on one autonomous system with lit fibre between them, so traffic between two RMH halls never touches the public internet and is never billed as egress.',
          })}
        </p>
      </header>

      <section
        className="nw-board"
        aria-label={t('net-board-label', { defaultValue: 'Backbone diagram and trip planner' })}
      >
        <div className="nw-plate">
          {(['wide', 'tall'] as const).map((layout) => (
            <Diagram
              key={layout}
              layout={layout}
              from={from}
              to={to}
              route={route}
              sites={sites}
              city={city}
              pick={pick}
              label={t('net-map-label', {
                defaultValue:
                  'The backbone as a transit diagram: six campus stations on five coloured trunk lines, with the round trip in milliseconds on each line.',
              })}
            />
          ))}
          <ul className="nw-key" aria-label={t('net-key', { defaultValue: 'Key' })}>
            <li>
              <b>{BACKBONE_GBPS}G</b> {t('net-stat-backbone-desc', { defaultValue: 'Between campuses, diverse paths' })}
            </li>
            <li>
              <b>{PEERS}+</b>{' '}
              {t('net-stat-peers-desc-v2', { defaultValue: 'Settlement-free, {{n}} exchanges', n: EXCHANGES })}
            </li>
            <li>
              <b>{TRANSIT_PROVIDERS}</b>{' '}
              {t('net-stat-transit-desc', { defaultValue: 'Providers, so none holds a route' })}
            </li>
            <li>
              <b>{SCRUB_TBPS} Tbps</b> {t('net-stat-scrub-desc', { defaultValue: 'Mitigation capacity, always on' })}
            </li>
            <li className="nw-key-unit">
              {t('net-key-unit', { defaultValue: 'Figures on the lines: median round trip, ms' })}
            </li>
          </ul>
        </div>

        <aside className="nw-trip" aria-labelledby="nw-trip-h">
          <h2 id="nw-trip-h" className="nw-h2">
            {t('net-trip-title', { defaultValue: 'Plan a trip' })}
          </h2>
          <div className="nw-sel">
            <label htmlFor={fromId}>{t('net-matrix-from', { defaultValue: 'From' })}</label>
            <select id={fromId} className="nw-select" value={from} onChange={(e) => setFrom(e.target.value)}>
              <option value="">{t('net-trip-any', { defaultValue: 'Choose a campus' })}</option>
              {sites.map((s) => (
                <option key={s.code} value={s.code}>
                  {s.code} {city(s.code)}
                </option>
              ))}
            </select>
            <label htmlFor={toId}>{t('net-trip-to', { defaultValue: 'To' })}</label>
            <select id={toId} className="nw-select" value={to} onChange={(e) => setTo(e.target.value)}>
              <option value="">{t('net-trip-any', { defaultValue: 'Choose a campus' })}</option>
              {sites.map((s) => (
                <option key={s.code} value={s.code}>
                  {s.code} {city(s.code)}
                </option>
              ))}
            </select>
          </div>
          <div className="nw-result" role="status" aria-live="polite">
            {route ? (
              <p className="nw-time">
                <span className="nw-ms">{route.ms}</span> <span className="nw-unit">ms</span>
              </p>
            ) : null}
            <p className="nw-summary">{summary}</p>
          </div>
          {hereList.length ? (
            <div className="nw-here">
              <h3 className="nw-h3">{t('net-here', { defaultValue: 'From {{a}}', a: from })}</h3>
              <ul>
                {hereList.map((x) => (
                  <li key={x.code}>
                    <button
                      type="button"
                      className="nw-here-btn"
                      aria-pressed={x.code === to}
                      onClick={() => setTo(x.code === to ? '' : x.code)}
                    >
                      <span className="nw-here-name">
                        {city(x.code)} <span className="nw-mono">{x.code}</span>
                      </span>
                      <span className="nw-mono nw-here-ms">
                        {x.r.ms}
                        {x.r.relayed ? (
                          <span aria-label={t('net-via-flag', { defaultValue: 'by relay' })}> ↷</span>
                        ) : null}
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
              <p className="nw-fine">
                {t('net-via-note', { defaultValue: '↷ marks a trip quicker by relay than direct.' })}
              </p>
            </div>
          ) : null}
        </aside>
      </section>

      <section className="nw-sec nw-lines-sec" aria-labelledby="nw-s1">
        <p className="nw-kicker">{t('net-s1-kicker', { defaultValue: 'Latency' })}</p>
        <h2 id="nw-s1" className="nw-h2">
          {t('net-s1-heading', { defaultValue: 'The matrix, measured rather than modelled' })}
        </h2>
        <p className="nw-text">
          {t('net-s1-lede', {
            defaultValue:
              'Median round trip between campuses over the backbone, sampled every minute for the last ninety days. These are the numbers a replication design should be built against — not great-circle distance divided by the speed of light in glass.',
          })}
        </p>
        <p className="nw-text">
          {t('net-trunks-note', {
            defaultValue: 'The five lines are the five shortest links that join all six campuses: {{list}}.',
            list: trunkList.map((x) => `${x.a} ${x.b} ${x.ms} ms`).join(', '),
          })}
        </p>
        <details className="nw-details">
          <summary>{t('net-table-toggle', { defaultValue: 'Read it as a table' })}</summary>
          <div className="nw-table-wrap">
            <table className="nw-table">
              <caption>
                {from
                  ? t('net-matrix-caption-lit', {
                      defaultValue: 'Median round-trip time, milliseconds · 90-day sample · {{code}} lit',
                      code: from,
                    })
                  : t('net-matrix-caption', { defaultValue: 'Median round-trip time, milliseconds · 90-day sample' })}
              </caption>
              <thead>
                <tr>
                  <th scope="col">{t('net-matrix-from', { defaultValue: 'From' })}</th>
                  {sites.map((s) => (
                    <th key={s.code} scope="col" className={from === s.code ? 'is-lit' : undefined}>
                      {s.code}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {sites.map((a) => (
                  <tr key={a.code} className={from === a.code ? 'is-lit' : undefined}>
                    <th scope="row">{a.code}</th>
                    {sites.map((b) => {
                      const ms = rtt(a.code, b.code);
                      return (
                        <td key={b.code} className={from === b.code ? 'is-lit' : undefined}>
                          {ms === null ? '—' : ms}
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </details>
      </section>

      <section className="nw-sec nw-service" aria-labelledby="nw-s2">
        <p className="nw-kicker">{t('net-s2-kicker', { defaultValue: 'Connectivity' })}</p>
        <h2 id="nw-s2" className="nw-h2">
          {t('net-s2-heading', { defaultValue: 'How traffic actually leaves the building' })}
        </h2>
        <ol className="nw-routes">
          {[
            {
              id: '1',
              name: t('net-c1-name', { defaultValue: 'Blended IP transit' }),
              desc: t('net-c1-desc', {
                defaultValue:
                  'Four upstreams and 640+ settlement-free peers, blended by a route optimiser that prefers the shortest measured path rather than the cheapest one. Commit by the gigabit, burst to 95th percentile.',
              }),
            },
            {
              id: '2',
              name: t('net-c2-name', { defaultValue: 'Cloud on-ramps' }),
              desc: t('net-c2-desc', {
                defaultValue:
                  'Direct private circuits into the major public clouds from every campus, provisioned in a day, so a hybrid estate is a VLAN rather than a VPN over the open internet.',
              }),
            },
            {
              id: '3',
              name: t('net-c3-name', { defaultValue: 'Cross-connects' }),
              desc: t('net-c3-desc', {
                defaultValue:
                  'Single-mode fibre to any other tenant or carrier in the building for a one-time install fee. No recurring rent, and the patch is documented in your portal with both ends named.',
              }),
            },
            {
              id: '4',
              name: t('net-c4-name', { defaultValue: 'Bring your own AS' }),
              desc: t('net-c4-desc', {
                defaultValue:
                  'Announce your own prefixes over our ports, or land your own carriers in your own cage. Buying space here does not oblige you to buy bandwidth here.',
              }),
            },
          ].map((it) => (
            <li key={it.id}>
              <span className="nw-bullet" aria-hidden="true">
                {it.id}
              </span>
              <h3 className="nw-h3">{it.name}</h3>
              <p className="nw-text">{it.desc}</p>
            </li>
          ))}
        </ol>
      </section>

      <section className="nw-sec nw-alerts" aria-labelledby="nw-s3">
        <p className="nw-kicker">{t('net-s3-kicker', { defaultValue: 'Under attack' })}</p>
        <h2 id="nw-s3" className="nw-h2">
          {t('net-s3-heading', { defaultValue: 'Mitigation that is on before the page loads' })}
        </h2>
        <p className="nw-text">
          {t('net-s3-lede', {
            defaultValue:
              'Volumetric scrubbing is always in path rather than triggered by a support ticket, because a mitigation that starts after a human notices has already missed the first four minutes.',
          })}
        </p>
        <dl className="nw-dl">
          {[
            [
              t('net-ddos-capacity', { defaultValue: 'Capacity' }),
              t('net-ddos-capacity-desc', {
                defaultValue:
                  '18 Tbps of scrubbing across six centres, sized against the largest attack seen on the internet rather than the largest we have taken.',
              }),
            ],
            [
              t('net-ddos-detect', { defaultValue: 'Detection' }),
              t('net-ddos-detect-desc', {
                defaultValue:
                  'Flow telemetry sampled at every border, with automatic diversion inside 10 seconds of a signature crossing threshold.',
              }),
            ],
            [
              t('net-ddos-l7', { defaultValue: 'Application layer' }),
              t('net-ddos-l7-desc', {
                defaultValue:
                  'Optional reverse proxy with rate limiting and bot scoring, for the attacks that arrive as valid requests at a plausible rate.',
              }),
            ],
            [
              t('net-ddos-report', { defaultValue: 'Afterwards' }),
              t('net-ddos-report-desc', {
                defaultValue:
                  'A written incident report within one working day, including what got through, not only what was stopped.',
              }),
            ],
          ].map(([term, body]) => (
            <div key={term}>
              <dt>{term}</dt>
              <dd>{body}</dd>
            </div>
          ))}
        </dl>
      </section>

      <footer className="nw-peer">
        <p className="nw-kicker">{t('net-cta-kicker', { defaultValue: 'Peering' })}</p>
        <h2 className="nw-h2">{t('net-cta-heading', { defaultValue: 'Open peering policy' })}</h2>
        <p className="nw-text">
          {t('net-cta-body', {
            defaultValue:
              'We peer with anyone at any exchange we are on, with no ratio requirement and no minimum traffic. Send a note and a PeeringDB entry and it will be up within a week.',
          })}
        </p>
        <div className="nw-peer-row">
          <DcLink to="/rmh-datacenter/contact" intent="Peering" className="nw-btn">
            {t('net-cta-button', { defaultValue: 'Ask about peering' })}
          </DcLink>
          <a className="nw-mail nw-mono" href="mailto:peering@rmhdatacenter.com">
            peering@rmhdatacenter.com
          </a>
        </div>
      </footer>
    </div>
  );
}
