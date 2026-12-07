/**
 * Figures drawn from real formulas (lib/adaptive-intelligence/neuro.ts), as
 * inline SVG with a text alternative. Nothing here is a picture of a result:
 * each is computed when the page renders, with the same numbers on the server
 * and in the browser.
 */
import { useMemo } from 'react';
import type { ReactNode } from 'react';
import {
  BRUNEL_MINI,
  IZHIKEVICH_KINDS,
  brunelRaster,
  hhDtStudy,
  hhRun,
  izhikevichTrace,
  lifRate,
  lifTrace,
} from '@/lib/adaptive-intelligence/neuro';
import type { IzhikevichKind } from '@/lib/adaptive-intelligence/neuro';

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

const path = (xs: number[], ys: number[], X: (v: number) => number, Y: (v: number) => number) =>
  xs.map((x, i) => `${i ? 'L' : 'M'}${f(X(x))} ${f(Y(ys[i]!))}`).join('');

/** A LIF voltage trace under constant current, with its spike count. */
export function LifFigure({
  current = 0.8,
  labels,
  caption,
}: {
  current?: number;
  labels: { x: string; y: string; alt: string };
  caption: ReactNode;
}) {
  const tr = useMemo(() => lifTrace(current, 200, 0.1), [current]);
  const X = (v: number) => px(v, 0, 200);
  const Y = (v: number) => py(v, -75, -45);
  return (
    <Fig alt={labels.alt} caption={caption}>
      <Axes
        x={labels.x}
        y={labels.y}
        xt={[0, 50, 100, 150, 200].map((v) => [v, X(v)])}
        yt={[-70, -60, -50].map((v) => [v, Y(v)])}
      />
      <line className="k-fig-th" x1={M.l} x2={W - M.r} y1={Y(-50)} y2={Y(-50)} />
      <path className="k-fig-line" d={path(tr.t, tr.v, X, Y)} />
      {tr.spikes.map((s) => (
        <line key={s} className="k-fig-spike" x1={X(s)} x2={X(s)} y1={Y(-50)} y2={M.t} />
      ))}
    </Fig>
  );
}

/** The analytic f-I curve of the LIF neuron, with the numerically measured rate at a few currents as points. */
export function FiFigure({ labels, caption }: { labels: { x: string; y: string; alt: string }; caption: ReactNode }) {
  const data = useMemo(() => {
    const xs: number[] = [];
    const ys: number[] = [];
    for (let i = 0; i <= 60; i++) {
      const I = 0.4 + (i / 60) * 1.2;
      xs.push(I);
      ys.push(lifRate(I));
    }
    const pts = [0.6, 0.9, 1.2, 1.5].map((I) => ({ I, r: lifTrace(I, 1000, 0.1).spikes.length }));
    return { xs, ys, pts };
  }, []);
  const X = (v: number) => px(v, 0.4, 1.6);
  const Y = (v: number) => py(v, 0, 120);
  return (
    <Fig alt={labels.alt} caption={caption}>
      <Axes
        x={labels.x}
        y={labels.y}
        xt={[0.4, 0.8, 1.2, 1.6].map((v) => [v, X(v)])}
        yt={[0, 40, 80, 120].map((v) => [v, Y(v)])}
      />
      <path className="k-fig-line" d={path(data.xs, data.ys, X, Y)} />
      {data.pts.map((p) => (
        <circle key={p.I} className="k-fig-dot" cx={X(p.I)} cy={Y(p.r)} r={4} />
      ))}
    </Fig>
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

/** Hodgkin-Huxley action potentials at dt 0.01 ms (RK4), the reference trace for the dt study. */
export function HhFigure({ labels, caption }: { labels: { x: string; y: string; alt: string }; caption: ReactNode }) {
  const run = useMemo(() => hhRun('rk4', 0.01, 10, 40), []);
  const X = (v: number) => px(v, 0, 40);
  const Y = (v: number) => py(v, -80, 50);
  return (
    <Fig alt={labels.alt} caption={caption}>
      <Axes
        x={labels.x}
        y={labels.y}
        xt={[0, 10, 20, 30, 40].map((v) => [v, X(v)])}
        yt={[-80, -40, 0, 40].map((v) => [v, Y(v)])}
      />
      <path className="k-fig-line" d={path(run.t, run.v, X, Y)} />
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

/** The four Izhikevich firing patterns, one small trace each. */
export function IzhikevichFigure({
  names,
  alt,
  caption,
}: {
  names: Record<IzhikevichKind['id'], string>;
  alt: string;
  caption: ReactNode;
}) {
  const traces = useMemo(
    () => IZHIKEVICH_KINDS.map((k) => ({ k, tr: izhikevichTrace(k, k.id === 'fs' ? 14 : 10, 200) })),
    [],
  );
  const rowH = 58;
  return (
    <figure className="k-figure">
      <svg viewBox={`0 0 ${W} ${rowH * 4 + 8}`} role="img" aria-label={alt} className="k-fig-svg">
        {traces.map(({ k, tr }, row) => {
          const X = (v: number) => 90 + (v / 200) * (W - 100);
          const Y = (v: number) => row * rowH + 6 + ((35 - v) / 105) * (rowH - 12);
          return (
            <g key={k.id}>
              <text className="k-ax" x={4} y={row * rowH + 30}>
                {names[k.id]}
              </text>
              <path className="k-fig-line" d={path(tr.t, tr.v, X, Y)} />
            </g>
          );
        })}
      </svg>
      <figcaption className="k-small">{caption}</figcaption>
    </figure>
  );
}
