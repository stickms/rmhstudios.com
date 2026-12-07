/**
 * Figures drawn from real formulas (lib/adaptive-intelligence/neuro.ts), as
 * inline SVG with a text alternative. Nothing here is a picture of a result:
 * each is computed when the page renders, with the same numbers on the server
 * and in the browser.
 */
import { useMemo } from 'react';
import type { ReactNode } from 'react';
import { BRUNEL_MINI, brunelRaster, hhDtStudy } from '@/lib/adaptive-intelligence/neuro';

const W = 560;
const H = 260;
const M = { l: 52, r: 14, t: 14, b: 40 };

const px = (v: number, lo: number, hi: number) => M.l + ((v - lo) / (hi - lo)) * (W - M.l - M.r);
const py = (v: number, lo: number, hi: number) => H - M.b - ((v - lo) / (hi - lo)) * (H - M.t - M.b);
const f = (n: number) => Math.round(n * 10) / 10;

function Fig({ caption, alt, children }: { caption: ReactNode; alt: string; children: ReactNode }) {
  return (
    <figure className="k-figure">
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={alt} className="k-fig-svg">
        {children}
      </svg>
      <figcaption className="k-small">{caption}</figcaption>
    </figure>
  );
}

function Axes({ x, y, xt, yt }: { x: string; y: string; xt: (string | number)[][]; yt: (string | number)[][] }) {
  // xt / yt: [value, position-in-px]
  return (
    <g className="k-ax">
      <line x1={M.l} x2={W - M.r} y1={H - M.b} y2={H - M.b} />
      <line x1={M.l} x2={M.l} y1={M.t} y2={H - M.b} />
      {xt.map(([v, p]) => (
        <text key={`x${v}`} x={p as number} y={H - M.b + 16} textAnchor="middle">
          {v}
        </text>
      ))}
      {yt.map(([v, p]) => (
        <text key={`y${v}`} x={M.l - 6} y={(p as number) + 4} textAnchor="end">
          {v}
        </text>
      ))}
      <text x={(M.l + W - M.r) / 2} y={H - 6} textAnchor="middle">
        {x}
      </text>
      <text transform={`translate(12 ${(M.t + H - M.b) / 2}) rotate(-90)`} textAnchor="middle">
        {y}
      </text>
    </g>
  );
}

/** A spike raster from the miniature Brunel network, and its measured rate and CV. */
export function useBrunel() {
  return useMemo(() => brunelRaster(BRUNEL_MINI), []);
}

export function RasterFigure({
  labels,
  caption,
}: {
  labels: { x: string; y: string; alt: string };
  caption: (r: { rate: number; cv: number; n: number }) => ReactNode;
}) {
  const r = useBrunel();
  const from = r.T - 100;
  const X = (v: number) => px(v, from, r.T);
  const Y = (i: number) => py(i, 0, r.n);
  // Show every 4th neuron so the markup stays small.
  const dots = r.spikes.filter(([t, i]) => t >= from && i % 4 === 0);
  return (
    <Fig alt={labels.alt} caption={caption({ rate: r.rate, cv: r.cv, n: r.n })}>
      <Axes
        x={labels.x}
        y={labels.y}
        xt={[0, 25, 50, 75, 100].map((v) => [v, X(from + v)])}
        yt={[0, r.nE, r.n].map((v) => [v, Y(v)])}
      />
      <line className="k-fig-th" x1={M.l} x2={W - M.r} y1={Y(r.nE)} y2={Y(r.nE)} />
      {dots.map(([t, i], k) => (
        <rect key={k} className={i < r.nE ? 'k-fig-ex' : 'k-fig-in'} x={f(X(t))} y={f(Y(i))} width={1.4} height={1.4} />
      ))}
    </Fig>
  );
}

/** First-spike error against dt, log-log, for Euler and RK4. */
export function DtFigure({
  labels,
  caption,
}: {
  labels: { x: string; y: string; alt: string; euler: string; rk4: string };
  caption: (reference: number) => ReactNode;
}) {
  const study = useMemo(() => hhDtStudy(), []);
  const lx = (dt: number) => px(Math.log10(dt), -2.1, -0.6);
  const ly = (e: number) => py(Math.log10(Math.max(e, 1e-6)), -6, 0);
  const series = (k: 'euler' | 'rk4') => study.points.map((p) => `${f(lx(p.dt))} ${f(ly(p[k]))}`);
  return (
    <Fig alt={labels.alt} caption={caption(study.reference)}>
      <Axes
        x={labels.x}
        y={labels.y}
        xt={[0.01, 0.025, 0.05, 0.1, 0.2].map((v) => [v, lx(v)])}
        yt={[-6, -4, -2, 0].map((v) => [`1e${v}`, py(v, -6, 0)])}
      />
      <path className="k-fig-line" d={`M${series('euler').join('L')}`} />
      <path className="k-fig-line k-fig-line--b" d={`M${series('rk4').join('L')}`} />
      <text className="k-fig-label" x={lx(0.012)} y={ly(study.points[4]!.euler) - 8}>
        {labels.euler}
      </text>
      <text className="k-fig-label k-fig-label--b" x={lx(0.012)} y={ly(study.points[4]!.rk4) + 16}>
        {labels.rk4}
      </text>
    </Fig>
  );
}

