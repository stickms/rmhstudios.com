/**
 * The simulations index, composed from the page kit (kit.tsx) as a product page. A launch line, then the plate on the
 * stage, in the manner of a Hertzsprung-Russell diagram: the five studies plotted like stars on log-log axes, network
 * size across and run cost up, each a disc sized by memory. The ladder of scale rungs runs through them as the sequence;
 * the mouse and the human sit on it as open rings with no study yet. The values are the page's own arithmetic
 * (lib/adaptive-intelligence/compute.ts), at the stated defaults. Then the studies as a bento of tiles in plate order,
 * each with its three numbers, and the close. At phone width the plate carries numerals and the tiles are the reading.
 *
 * Still path: discs are fully drawn; hover or focus draws the pair of guide lines to the axes with the values.
 */
import { useId } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Cta, Hero, SectionHead, Tile } from '../kit';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useSimulations } from '../simulations';
import { Pow } from '../Pow';
import { RUNGS, formatSi, rungEstimate } from '@/lib/adaptive-intelligence/compute';
import type { Rung } from '@/lib/adaptive-intelligence/compute';
import type { SimulationId } from '@/lib/adaptive-intelligence/simulations';
import './simulations.css';

interface Star {
  id: SimulationId;
  rung: Rung['id'];
  dt: number;
  /** When a study sweeps its step, the range of dt it covers (ms). */
  sweep?: readonly [number, number];
  /** Bytes per synapse the study's hardware stores, where it is not the default 8. */
  bytesPerSynapse?: number;
  /** Label placement at 1000 px wide: offset and which side the text sits on. */
  at: { dx: number; dy: number; end?: boolean };
}

/** Where each study sits: its rung's network, at the step the study uses. The port is plotted at its source network. */
const STARS: readonly Star[] = [
  { id: 'brunel-2000', rung: 'brunel', dt: 0.1, at: { dx: 26, dy: -10 } },
  { id: 'potjans-diesmann', rung: 'microcircuit', dt: 0.1, at: { dx: 26, dy: -12 } },
  { id: 'c-elegans', rung: 'worm', dt: 0.5, at: { dx: 22, dy: 6 } },
  { id: 'hh-dt-study', rung: 'neuron', dt: 0.025, sweep: [0.2, 0.01], at: { dx: 22, dy: 8 } },
  { id: 'neuromorphic-port', rung: 'brunel', dt: 1, bytesPerSynapse: 1, at: { dx: -26, dy: 26, end: true } },
];
const ROMAN: Record<SimulationId, string> = {
  'brunel-2000': 'I',
  'potjans-diesmann': 'II',
  'c-elegans': 'III',
  'hh-dt-study': 'IV',
  'neuromorphic-port': 'V',
};

const rungById = (id: Rung['id']) => RUNGS.find((r) => r.id === id)!;
const lg = (v: number) => Math.log10(Math.max(v, 1));

function point(rung: Rung, dt: number, bytesPerSynapse = 8) {
  const e = rungEstimate(rung, dt);
  const mem = e.synapses * bytesPerSynapse + rung.neurons * 64;
  return { x: lg(rung.neurons), y: Math.log10(e.flopPerSecond), flop: e.flopPerSecond, mem };
}
const radius = (mem: number) => 3 + 1.4 * (Math.log10(Math.max(mem, 1)) - 1.5);

const X0 = 0;
const X1 = 11;
const Y0 = 4;
const Y1 = 17;

function Plate({
  compact,
  names,
  labels,
}: {
  compact: boolean;
  names: Record<SimulationId, string>;
  labels: { x: string; y: string; alt: string; seq: string; ladder: string; mem: string; mouse: string; human: string };
}) {
  const lf = useLocaleFormat();
  const hatch = useId();
  const W = compact ? 400 : 1000;
  const H = compact ? 540 : 640;
  const m = compact ? { l: 54, r: 16, t: 20, b: 58 } : { l: 78, r: 28, t: 28, b: 64 };
  const X = (v: number) => m.l + ((v - X0) / (X1 - X0)) * (W - m.l - m.r);
  const Y = (v: number) => H - m.b - ((v - Y0) / (Y1 - Y0)) * (H - m.t - m.b);
  const decX = Array.from({ length: X1 - X0 + 1 }, (_, i) => X0 + i);
  const decY = Array.from({ length: Y1 - Y0 + 1 }, (_, i) => Y0 + i);
  const minor: number[] = [];
  for (let d = X0; d < X1; d++) for (let k = 2; k <= 9; k++) minor.push(d + Math.log10(k));
  const minorY: number[] = [];
  for (let d = Y0; d < Y1; d++) for (let k = 2; k <= 9; k++) minorY.push(d + Math.log10(k));
  const ladder = [...RUNGS]
    .sort((a, b) => a.neurons - b.neurons)
    .map((r) => point(r, 0.1))
    .map((p) => `${X(p.x).toFixed(1)} ${Y(p.y).toFixed(1)}`);
  // The sequence: networks of 1,000 synapses per neuron at 5 Hz, dt 0.1 ms: F = N (1e4 + 1000 * 5 * 10) = 6e4 N.
  const band = (off: number) => [X0, X1].map((x) => `${X(x).toFixed(1)} ${Y(x + Math.log10(6e4) + off).toFixed(1)}`);
  const open = [rungById('mouse'), rungById('human')].map((r) => ({ r, ...point(r, 0.1) }));
  const fs = 11;
  const tx = (v: number) => (compact && v % 2 !== 0 ? null : <Pow n={v} />);
  const ty = (v: number) => (compact && v % 3 !== 1 ? null : <Pow n={v} />);
  return (
    <svg
      className={compact ? 'hr-svg hr-svg--compact' : 'hr-svg hr-svg--wide'}
      viewBox={`0 0 ${W} ${H}`}
      role="group"
      aria-label={labels.alt}
      style={{ direction: 'ltr' }}
    >
      <defs>
        <pattern id={hatch} width="4" height="4" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <rect width="4" height="4" className="hr-hatch-bg" />
          <line x1="0" y1="0" x2="0" y2="4" className="hr-hatch-line" />
        </pattern>
      </defs>
      <g className="hr-grid" aria-hidden="true">
        {minor.map((v) => (
          <line key={`mx${v}`} className="hr-minor" x1={X(v)} x2={X(v)} y1={Y(Y1)} y2={Y(Y0)} />
        ))}
        {minorY.map((v) => (
          <line key={`my${v}`} className="hr-minor" x1={X(X0)} x2={X(X1)} y1={Y(v)} y2={Y(v)} />
        ))}
        {decX.map((v) => (
          <line key={`x${v}`} className="hr-major" x1={X(v)} x2={X(v)} y1={Y(Y1)} y2={Y(Y0)} />
        ))}
        {decY.map((v) => (
          <line key={`y${v}`} className="hr-major" x1={X(X0)} x2={X(X1)} y1={Y(v)} y2={Y(v)} />
        ))}
        <rect className="hr-frame" x={X(X0)} y={Y(Y1)} width={X(X1) - X(X0)} height={Y(Y0) - Y(Y1)} />
        {decX.map((v) => (
          <text key={`tx${v}`} className="hr-num" x={X(v)} y={Y(Y0) + 18} textAnchor="middle" fontSize={fs}>
            {tx(v)}
          </text>
        ))}
        {decY.map((v) => (
          <text key={`ty${v}`} className="hr-num" x={X(X0) - 8} y={Y(v) + 4} textAnchor="end" fontSize={fs}>
            {ty(v)}
          </text>
        ))}
        <text className="hr-axis" x={(X(X0) + X(X1)) / 2} y={H - 14} textAnchor="middle">
          {labels.x}
        </text>
        <text
          className="hr-axis"
          transform={`translate(${compact ? 14 : 20} ${(Y(Y0) + Y(Y1)) / 2}) rotate(-90)`}
          textAnchor="middle"
        >
          {labels.y}
        </text>
        {/* the sequence: a band one decade wide through the networks of 1,000 synapses per neuron at 5 Hz */}
        <polygon
          className="hr-band"
          points={`${band(0.5).join(' ')} ${band(-0.5).reverse().join(' ')}`}
        />
        <polyline className="hr-ladder" points={ladder.join(' ')} />
      </g>
      {open.map(({ r, x, y, mem }) => (
        <g key={r.id} className="hr-open" aria-hidden="true">
          <circle cx={X(x)} cy={Y(y)} r={radius(mem)} />
          <text
            x={X(x) - radius(mem) - 8}
            y={Y(y) + 4}
            textAnchor="end"
          >
            {r.id === 'mouse' ? labels.mouse : labels.human}
          </text>
        </g>
      ))}
      {STARS.map((s, i) => {
        const r = rungById(s.rung);
        const p = point(r, s.dt, s.bytesPerSynapse);
        const cx = X(p.x);
        const cy = Y(p.y);
        const rad = radius(p.mem);
        const hit = Math.max(22, rad + 6);
        const name = names[s.id];
        return (
          <Link
            key={s.id}
            to="/adaptive-intelligence/simulations/$simulation"
            params={{ simulation: s.id }}
            className={`hr-star hr-star--${s.id === 'neuromorphic-port' ? 'ring' : 'solid'}`}
            style={{ '--i': i } as React.CSSProperties}
            aria-label={`${ROMAN[s.id]}. ${name}: ${lf.number(r.neurons)}, ${formatSi(p.flop, 'FLOP/s')}`}
          >
            <g className="hr-cross" aria-hidden="true">
              <line x1={X(X0)} x2={cx} y1={cy} y2={cy} />
              <line x1={cx} x2={cx} y1={cy} y2={Y(Y0)} />
              <text x={X(X0) + 6} y={cy - 6}>
                {formatSi(p.flop, 'FLOP/s')}
              </text>
              <text x={cx + 6} y={Y(Y0) - 8}>
                {lf.number(r.neurons)}
              </text>
            </g>
            {s.sweep ? (
              <line
                className="hr-sweep"
                x1={cx}
                x2={cx}
                y1={Y(Math.log10(1e4 / s.sweep[1]))}
                y2={Y(Math.log10(1e4 / s.sweep[0]))}
              />
            ) : null}
            <circle className="hr-ringfocus" cx={cx} cy={cy} r={rad + 7} />
            <circle
              className="hr-disc"
              cx={cx}
              cy={cy}
              r={rad}
              style={s.id === 'neuromorphic-port' ? { fill: `url(#${hatch})` } : undefined}
            />
            <circle className="hr-hit" cx={cx} cy={cy} r={hit} />
            {compact ? (
              <text className="hr-name hr-name--n" x={cx + rad + 6} y={cy + 5}>
                {ROMAN[s.id]}
              </text>
            ) : (
              <text
                className="hr-name"
                x={cx + s.at.dx}
                y={cy + s.at.dy}
                textAnchor={s.at.end ? 'end' : 'start'}
              >
                <tspan className="hr-roman">{ROMAN[s.id]}. </tspan>
                {name}
              </text>
            )}
          </Link>
        );
      })}
      {/* the key: what the line, the band and the discs are */}
      <g className="hr-key-block" aria-hidden="true" transform={`translate(${X(X0) + 16} ${Y(Y1) + 22})`}>
        <line className="hr-ladder" x1={0} x2={34} y1={0} y2={0} />
        <text x={44} y={4}>
          {labels.ladder}
        </text>
        <rect className="hr-band" x={0} y={16} width={34} height={12} />
        <text x={44} y={26}>
          {labels.seq}
        </text>
      </g>
      <g
        className="hr-legend"
        aria-hidden="true"
        transform={`translate(${W - m.r - (compact ? 156 : 270)} ${Y(Y0) - (compact ? 60 : 72)})`}
      >
        <text className="hr-legend-t" x={0} y={-radius(1e12) - 10}>
          {labels.mem}
        </text>
        {[1e3, 1e6, 1e9, 1e12].map((mem, k) => (
          <g key={mem} transform={`translate(${radius(1e12) + k * (compact ? 38 : 64)} 0)`}>
            <circle r={radius(mem)} />
            <text y={radius(1e12) + 15} textAnchor="middle">
              {memLabel(mem)}
            </text>
          </g>
        ))}
      </g>
    </svg>
  );
}

const memLabel = (m: number) => ({ 1e3: '1 kB', 1e6: '1 MB', 1e9: '1 GB', 1e12: '1 TB' })[m] ?? '';
export default function SimulationsPage() {
  const { t } = useTranslation('c-rmhtech');
  const lf = useLocaleFormat();
  const sims = useSimulations();
  const names: Record<SimulationId, string> = {
    'brunel-2000': t('simsidx.name.brunel', { defaultValue: 'Brunel network' }),
    'potjans-diesmann': t('simsidx.name.pd', { defaultValue: 'Potjans–Diesmann column' }),
    'c-elegans': t('simsidx.name.ce', { defaultValue: 'C. elegans connectome' }),
    'hh-dt-study': t('simsidx.name.dt', { defaultValue: 'Hodgkin–Huxley time step' }),
    'neuromorphic-port': t('simsidx.name.nm', { defaultValue: 'Neuromorphic port' }),
  };
  const labels = {
    x: t('simsidx.x', { defaultValue: 'Neurons in the network (logarithmic)' }),
    y: t('simsidx.y', { defaultValue: 'Cost of a real-time run, FLOP/s (logarithmic)' }),
    alt: t('simsidx.alt', {
      defaultValue:
        'A plot of five simulation studies by network size and run cost, both logarithmic. The studies run from one neuron at about a hundred thousand FLOP per second to a 77,169-neuron column at about sixteen billion. The key below lists each with its numbers.',
    }),
    seq: t('simsidx.seq', { defaultValue: 'Networks with 1,000 synapses per neuron at 5 Hz' }),
    ladder: t('simsidx.ladder', { defaultValue: 'The scale ladder, one neuron to a human brain' }),
    mem: t('simsidx.mem', { defaultValue: 'Memory needed (disc area)' }),
    mouse: t('simsidx.mouse', { defaultValue: 'mouse brain, no study yet' }),
    human: t('simsidx.human', { defaultValue: 'human brain, no study yet' }),
  };
  const statLabels = {
    neurons: t('sims.tile.neurons', { defaultValue: 'Neurons' }),
    flop: t('sims.tile.flop', { defaultValue: 'Compute, real time' }),
    mem: t('sims.tile.mem', { defaultValue: 'Memory' }),
  };
  const order: SimulationId[] = ['brunel-2000', 'potjans-diesmann', 'c-elegans', 'hh-dt-study', 'neuromorphic-port'];
  return (
    <AiPage id="simulations" ground="paper">
      <Band ground="paper" width="wide" className="ai-sims-open" labelledBy="ai-h1">
        <Hero
          eyebrow={t('sims.kicker-2', { defaultValue: 'Size against cost' })}
          title={t('sims.hero.title-2', { defaultValue: 'Five studies.' })}
          turn={t('sims.hero.turn', { defaultValue: 'Every number checkable.' })}
          lede={t('sims.hero.line', {
            defaultValue:
              'Five studies on published models: a balanced network, a cortical column, a worm’s wiring diagram, an integrator study and a chip port. Each shows its parameters and where it can fail.',
          })}
        />
      </Band>

      <Band ground="screen" width="wide" className="ai-sims-plate" labelledBy="plate-h">
        <SectionHead
          id="plate-h"
          align="center"
          eyebrow={t('sims.plate.eyebrow', { defaultValue: 'The plate' })}
          title={t('sims.plate.title', { defaultValue: 'Network size against run cost' })}
        />
        <figure className="hr-plate" data-rise="">
          <div className="hr-sheet">
            <Plate compact={false} names={names} labels={labels} />
            <Plate compact names={names} labels={labels} />
          </div>
          <figcaption className="hr-cap">
            <span className="hr-cap-n">{t('simsidx.fig2-b', { defaultValue: 'Fig. 1.' })}</span>{' '}
            {t('simsidx.cap2', {
              defaultValue:
                'The five studies by size and cost. The dotted line is the scale ladder, one neuron to a human brain, and the band is the networks of 1,000 synapses per neuron at 5 Hz. Disc area grows with the memory the network needs; the open rings are rungs of the scale ladder with no study yet. Each study is placed at its rung’s network and its own time step; the hatched disc is the neuromorphic port, drawn at the Brunel network it starts from with a 1 ms chip step and one byte per synapse. The vertical line through the Hodgkin–Huxley disc spans its sweep of time steps, 0.2 to 0.01 ms.',
            })}
          </figcaption>
        </figure>
      </Band>

      <Band ground="paper" width="wide" className="ai-sims-list" labelledBy="hr-key-h">
        <SectionHead
          id="hr-key-h"
          eyebrow={t('sims.list.eyebrow', { defaultValue: 'In plate order' })}
          title={t('sims.list.title', { defaultValue: 'The studies' })}
          lede={t('sims.list.lede', {
            defaultValue:
              'Every number on these pages comes from the cited paper or is computed on the page. Where a result has not been run here, the page says so.',
          })}
        />
        <ol className="ai-tiles hr-key">
          {order.map((id, i) => {
            const c = sims.find((x) => x.id === id)!;
            const star = STARS.find((s) => s.id === id)!;
            const r = rungById(star.rung);
            const p = point(r, star.dt, star.bytesPerSynapse);
            return (
              <Tile
                key={id}
                as="li"
                span={i < 2 ? 6 : 4}
                className="hr-entry"
                eyebrow={
                  <>
                    <span className="hr-roman-n">{ROMAN[id]}</span>
                    <span aria-hidden="true"> · </span>
                    {c.field}
                  </>
                }
                title={
                  <Link to="/adaptive-intelligence/simulations/$simulation" params={{ simulation: id }} className="hr-entry-a">
                    {c.title}
                  </Link>
                }
                body={<p>{c.summary}</p>}
              >
                <dl className="hr-entry-data">
                  <div>
                    <dt>{statLabels.neurons}</dt>
                    <dd>{lf.number(r.neurons)}</dd>
                  </div>
                  <div>
                    <dt>{statLabels.flop}</dt>
                    <dd>{formatSi(p.flop, 'FLOP/s')}</dd>
                  </div>
                  <div>
                    <dt>{statLabels.mem}</dt>
                    <dd>{formatSi(p.mem, 'B')}</dd>
                  </div>
                </dl>
              </Tile>
            );
          })}
        </ol>
      </Band>

      <Band ground="sheet" width="base" className="ai-sims-close" labelledBy="sims-close-h">
        <Cta
          id="sims-close-h"
          title={t('sims.close.line', { defaultValue: 'Every run leaves a record you can execute again.' })}
          actions={
            <>
              <Link to="/adaptive-intelligence/ledger" className="ai-btn">
                {t('sims.close.ledger', { defaultValue: 'Open the Ledger' })}
              </Link>
              <Link to="/adaptive-intelligence/method" className="ai-btn ai-btn--ghost">
                {t('sims.close.method', { defaultValue: 'How we validate' })}
              </Link>
            </>
          }
        />
      </Band>
    </AiPage>
  );
}
