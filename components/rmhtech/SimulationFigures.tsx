/**
 * The figure of each simulation study, drawn as inline SVG from the study's own numbers (lib/adaptive-intelligence/
 * neuro.ts and the cited population counts), set into the line-printer listing as a proper plot: hairline axes, units,
 * a text alternative and a printed caption. One figure type per study: a raster (Brunel), eight layered populations
 * drawn to scale (Potjans-Diesmann), a ring of 302 nodes (C. elegans, no wiring drawn), a log-log convergence plot
 * (the dt study) and a quantisation staircase (the neuromorphic port). Computed when the page renders, so server and
 * browser agree.
 */
import { useId, useMemo } from 'react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { BRUNEL_MINI, brunelRaster, hhDtStudy, lifTrace } from '@/lib/adaptive-intelligence/neuro';
import type { SimulationId } from '@/lib/adaptive-intelligence/simulations';

const W = 400;
const H = 260;
const M = { l: 48, r: 14, t: 16, b: 40 };
const f = (n: number) => Math.round(n * 10) / 10;
const px = (v: number, lo: number, hi: number) => M.l + ((v - lo) / (hi - lo)) * (W - M.l - M.r);
const py = (v: number, lo: number, hi: number) => H - M.b - ((v - lo) / (hi - lo)) * (H - M.t - M.b);

/** The eight populations of the Potjans-Diesmann microcircuit, as published. They sum to 77,169. */
export const PD_POPULATIONS: readonly { id: string; n: number; inhibitory: boolean }[] = [
  { id: 'L2/3e', n: 20_683, inhibitory: false },
  { id: 'L2/3i', n: 5_834, inhibitory: true },
  { id: 'L4e', n: 21_915, inhibitory: false },
  { id: 'L4i', n: 5_479, inhibitory: true },
  { id: 'L5e', n: 4_850, inhibitory: false },
  { id: 'L5i', n: 1_065, inhibitory: true },
  { id: 'L6e', n: 14_395, inhibitory: false },
  { id: 'L6i', n: 2_948, inhibitory: true },
];

function Axes({ x, y, xt, yt }: { x: string; y: string; xt: [string | number, number][]; yt: [string | number, number][] }) {
  return (
    <g className="lp-ax">
      <line x1={M.l} x2={W - M.r} y1={H - M.b} y2={H - M.b} />
      <line x1={M.l} x2={M.l} y1={M.t} y2={H - M.b} />
      {xt.map(([v, p]) => (
        <g key={`x${v}`}>
          <line x1={p} x2={p} y1={H - M.b} y2={H - M.b + 4} />
          <text x={p} y={H - M.b + 15} textAnchor="middle">
            {v}
          </text>
        </g>
      ))}
      {yt.map(([v, p]) => (
        <g key={`y${v}`}>
          <line x1={M.l - 4} x2={M.l} y1={p} y2={p} />
          <text x={M.l - 7} y={p + 3.5} textAnchor="end">
            {v}
          </text>
        </g>
      ))}
      <text x={(M.l + W - M.r) / 2} y={H - 6} textAnchor="middle">
        {x}
      </text>
      <text transform={`translate(11 ${(M.t + H - M.b) / 2}) rotate(-90)`} textAnchor="middle">
        {y}
      </text>
    </g>
  );
}

function Svg({ alt, children }: { alt: string; children: ReactNode }) {
  return (
    <svg className="lp-fig" viewBox={`0 0 ${W} ${H}`} role="img" aria-label={alt} style={{ direction: 'ltr' }}>
      {children}
    </svg>
  );
}

function RasterFig({ alt }: { alt: { x: string; y: string; text: string } }) {
  const r = useMemo(() => brunelRaster(BRUNEL_MINI), []);
  const from = r.T - 100;
  const dots = r.spikes.filter(([t, i]) => t >= from && i % 4 === 0);
  return (
    <Svg alt={alt.text}>
      <Axes
        x={alt.x}
        y={alt.y}
        xt={[0, 25, 50, 75, 100].map((v) => [v, px(v, 0, 100)])}
        yt={[0, r.nE, r.n].map((v) => [v, py(v, 0, r.n)])}
      />
      <line className="lp-th" x1={M.l} x2={W - M.r} y1={py(r.nE, 0, r.n)} y2={py(r.nE, 0, r.n)} />
      {dots.map(([t, i], k) => (
        <rect key={k} className="lp-dot" x={f(px(t - from, 0, 100))} y={f(py(i, 0, r.n))} width={1.3} height={1.3} />
      ))}
    </Svg>
  );
}

export function useBrunelStats() {
  return useMemo(() => {
    const r = brunelRaster(BRUNEL_MINI);
    return { rate: r.rate, cv: r.cv, n: r.n };
  }, []);
}

function PdFig({ alt, tot, e, i }: { alt: string; tot: string; e: string; i: string }) {
  const hatch = useId();
  const lf = useLocaleFormat();
  const max = 22_000;
  const x0 = 74;
  const x1 = 372;
  const bar = 19;
  const gap = 8;
  return (
    <Svg alt={alt}>
      <defs>
        <pattern id={hatch} width="4" height="4" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <line x1="0" y1="0" x2="0" y2="4" className="lp-hatch" />
        </pattern>
      </defs>
      <g className="lp-ax">
        <line x1={x0} x2={x0} y1={12} y2={12 + 8 * (bar + gap)} />
        {PD_POPULATIONS.map((p, k) => {
          const y = 18 + k * (bar + gap);
          const w = (p.n / max) * (x1 - x0);
          return (
            <g key={p.id}>
              <text x={x0 - 8} y={y + bar / 2 + 3.5} textAnchor="end">
                {p.id}
              </text>
              <rect className={p.inhibitory ? 'lp-bar lp-bar--i' : 'lp-bar'} x={x0} y={y} width={w} height={bar} fill={p.inhibitory ? `url(#${hatch})` : undefined} />
              <text x={x0 + w + 6} y={y + bar / 2 + 3.5}>
                {lf.number(p.n)}
              </text>
            </g>
          );
        })}
        <text x={x0} y={H - 14}>
          {tot}
        </text>
        <text x={x1} y={H - 14} textAnchor="end">
          ■ {e}  ▨ {i}
        </text>
      </g>
    </Svg>
  );
}

function CeFig({ alt, centre, unit, note }: { alt: string; centre: string; unit: string; note: string }) {
  const cx = W / 2;
  const cy = 118;
  const R = 92;
  const dots = Array.from({ length: 302 }, (_, k) => {
    const a = (k / 302) * Math.PI * 2 - Math.PI / 2;
    return [f(cx + R * Math.cos(a)), f(cy + R * Math.sin(a)), k] as const;
  });
  return (
    <Svg alt={alt}>
      <g className="lp-ax">
        {dots.map(([x, y, k]) => (
          <circle key={k} className="lp-node" cx={x} cy={y} r={k % 50 === 0 ? 3 : 1.9} />
        ))}
        {[0, 50, 100, 150, 200, 250, 300].map((k) => {
          const a = (k / 302) * Math.PI * 2 - Math.PI / 2;
          return (
            <text key={k} x={cx + (R + 15) * Math.cos(a)} y={cy + (R + 15) * Math.sin(a) + 3.5} textAnchor="middle">
              {k}
            </text>
          );
        })}
        <text className="lp-big" x={cx} y={cy + 6} textAnchor="middle">
          {centre}
        </text>
        <text x={cx} y={cy + 24} textAnchor="middle">
          {unit}
        </text>
        <text x={cx} y={H - 12} textAnchor="middle">
          {note}
        </text>
      </g>
    </Svg>
  );
}

function DtFig({ labels }: { labels: { x: string; y: string; euler: string; rk4: string; alt: string } }) {
  const study = useMemo(() => hhDtStudy(), []);
  const lx = (dt: number) => px(Math.log10(dt), -2.1, -0.6);
  const ly = (e: number) => py(Math.log10(Math.max(e, 1e-6)), -6, 0);
  const series = (k: 'euler' | 'rk4') => study.points.map((p) => `${f(lx(p.dt))} ${f(ly(p[k]))}`);
  return (
    <Svg alt={labels.alt}>
      <Axes
        x={labels.x}
        y={labels.y}
        xt={[0.01, 0.025, 0.05, 0.1, 0.2].map((v) => [v, lx(v)])}
        yt={[-6, -4, -2, 0].map((v) => [`1e${v}`, py(v, -6, 0)])}
      />
      <path className="lp-trace" d={`M${series('euler').join('L')}`} />
      <path className="lp-trace lp-trace--b" d={`M${series('rk4').join('L')}`} />
      {study.points.map((p) => (
        <g key={p.dt}>
          <rect className="lp-dot lp-dot--sq" x={f(lx(p.dt) - 3)} y={f(ly(p.euler) - 3)} width={6} height={6} />
          <circle className="lp-dot lp-dot--o" cx={f(lx(p.dt))} cy={f(ly(p.rk4))} r={3.2} />
        </g>
      ))}
      <text className="lp-lab" x={f(lx(0.012))} y={f(ly(study.points[4]!.euler) - 9)}>
        ■ {labels.euler}
      </text>
      <text className="lp-lab" x={f(lx(0.012))} y={f(ly(study.points[4]!.rk4) + 17)}>
        ○ {labels.rk4}
      </text>
    </Svg>
  );
}

function NmFig({ labels }: { labels: { x: string; y: string; alt: string; exact: string } }) {
  const tr = useMemo(() => lifTrace(0.8, 100, 0.1), []);
  const lo = -72;
  const hi = -48;
  const quant = (v: number, bits: number) => {
    const levels = 2 ** bits - 1;
    const a = -70;
    const b = -50;
    return a + Math.round(((Math.min(b, Math.max(a, v)) - a) / (b - a)) * levels) * ((b - a) / levels);
  };
  const path = (fn: (v: number) => number, step: boolean) =>
    tr.t
      .map((t, i) => {
        const x = f(px(t, 0, 100));
        const y = f(py(fn(tr.v[i]!), lo, hi));
        return i === 0 ? `M${x} ${y}` : step ? `H${x}V${y}` : `L${x} ${y}`;
      })
      .join('');
  return (
    <Svg alt={labels.alt}>
      <Axes
        x={labels.x}
        y={labels.y}
        xt={[0, 25, 50, 75, 100].map((v) => [v, px(v, 0, 100)])}
        yt={[-70, -60, -50].map((v) => [v, py(v, lo, hi)])}
      />
      <path className="lp-trace lp-trace--q2" d={path((v) => quant(v, 2), true)} />
      <path className="lp-trace lp-trace--q4" d={path((v) => quant(v, 4), true)} />
      <path className="lp-trace lp-trace--q8" d={path((v) => quant(v, 8), true)} />
      <path className="lp-trace" d={path((v) => v, false)} />
      <g className="lp-ax">
        <text x={M.l + 6} y={M.t + 6}>{`── ${labels.exact}   ── 8 bit   - - 4 bit   ··· 2 bit`}</text>
      </g>
    </Svg>
  );
}

export function StudyFigure({ id }: { id: SimulationId }) {
  const { t } = useTranslation('c-rmhtech');
  if (id === 'brunel-2000')
    return (
      <RasterFig
        alt={{
          x: t('fig.raster.x', { defaultValue: 'time (ms, last 100 ms of the run)' }),
          y: t('fig.raster.y', { defaultValue: 'neuron index' }),
          text: t('fig.raster.alt', {
            defaultValue:
              'Spike raster of a miniature balanced network: excitatory neurons below the line, inhibitory above.',
          }),
        }}
      />
    );
  if (id === 'hh-dt-study')
    return (
      <DtFig
        labels={{
          x: t('fig.dt.x', { defaultValue: 'time step dt (ms)' }),
          y: t('fig.dt.y', { defaultValue: 'first-spike error (ms)' }),
          euler: t('fig.dt.euler', { defaultValue: 'forward Euler' }),
          rk4: t('fig.dt.rk4', { defaultValue: 'RK4' }),
          alt: t('fig.dt.alt', {
            defaultValue:
              'Log–log plot of first-spike time error against time step for forward Euler and RK4: Euler falls in proportion to dt, RK4 is orders of magnitude lower.',
          }),
        }}
      />
    );
  if (id === 'potjans-diesmann')
    return (
      <PdFig
        alt={t('fig.pd.alt', {
          defaultValue:
            'Eight bars drawn to scale, one per population of the cortical microcircuit, excitatory and inhibitory in layers 2/3, 4, 5 and 6; layers 4 and 2/3 excitatory are the largest at about twenty thousand neurons each. They sum to 77,169.',
        })}
        tot={t('fig.pd.total', { defaultValue: 'Σ = 77,169 neurons' })}
        e={t('fig.pd.e', { defaultValue: 'excitatory' })}
        i={t('fig.pd.i', { defaultValue: 'inhibitory' })}
      />
    );
  if (id === 'c-elegans')
    return (
      <CeFig
        alt={t('fig.ce.alt', {
          defaultValue: 'A ring of 302 dots, one for each neuron of the nematode, numbered every fiftieth. No wiring is drawn.',
        })}
        centre="302"
        unit={t('fig.ce.unit', { defaultValue: 'neurons' })}
        note={t('fig.ce.note', { defaultValue: 'No wiring drawn: the edges are the data, the parameters on them are not.' })}
      />
    );
  return (
    <NmFig
      labels={{
        x: t('fig.nm.x', { defaultValue: 'time (ms)' }),
        y: t('fig.nm.y', { defaultValue: 'membrane potential (mV)' }),
        exact: t('fig.nm.exact', { defaultValue: 'float' }),
        alt: t('fig.nm.alt', {
          defaultValue:
            'One simulated membrane potential, drawn exactly and rounded to 8, 4 and 2 bits between −70 and −50 mV: the 8-bit staircase hugs the curve, the 4-bit one is visibly coarse, the 2-bit one has only four levels.',
        }),
      }}
    />
  );
}

/** What each figure's printed caption says, per study. The Brunel and dt captions carry computed numbers. */
export function FigureCaption({ id }: { id: SimulationId }) {
  const { t } = useTranslation('c-rmhtech');
  const brunel = useBrunelStats();
  const dt = useMemo(() => (id === 'hh-dt-study' ? hhDtStudy() : null), [id]);
  if (id === 'brunel-2000')
    return (
      <>
        {t('fig.raster.caption', {
          defaultValue:
            '{{n}} neurons, every fourth drawn. Measured over the second half of the run: mean rate {{rate}} Hz, mean CV of inter-spike intervals {{cv}}. A CV near 1 would mean Poisson-like irregularity; this miniature is more regular than that, so the Emulator would not label it asynchronous irregular without the full-size run.',
          n: brunel.n,
          rate: brunel.rate.toFixed(1),
          cv: brunel.cv.toFixed(2),
        })}
      </>
    );
  if (id === 'hh-dt-study')
    return (
      <>
        {t('fig.dt.caption', {
          defaultValue:
            'Reference first spike at {{ref}} ms (RK4, dt = 0.001 ms). Euler’s error roughly halves each time dt halves, as a first-order method should. RK4’s sits near the floor set by the reference and by interpolating the crossing.',
          ref: dt!.reference.toFixed(3),
        })}
      </>
    );
  if (id === 'potjans-diesmann')
    return <>{t('fig.pd.caption', { defaultValue: 'Population sizes as published, drawn to scale. Layer 4 and layer 2/3 excitatory cells make up more than half of the column.' })}</>;
  if (id === 'c-elegans')
    return <>{t('fig.ce.caption', { defaultValue: 'Every neuron is a node; the order around the ring is arbitrary. The wiring is a table of edges and is not drawn: a drawing of it would look like a result, and it is an input.' })}</>;
  return <>{t('fig.nm.caption', { defaultValue: 'The same leaky integrate-and-fire trace (0.8 nA, computed here) rounded to fewer levels. Quantising a value is the cheapest thing a chip does to a network; the study measures what it does to the statistics.' })}</>;
}
