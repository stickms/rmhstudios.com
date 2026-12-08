/**
 * The engraved figure: a vellum plate with ruled axes in sepia ink, series in ultramarine, carmine and ochre (validated
 * for colour-vision deficiency on the vellum surface: dataviz validate_palette, 2026-12-06), dashed reference lines,
 * direct labels and a data table under every chart. Simulated data says so on the figure itself.
 *
 * Figures are pure functions of their inputs, so server and browser draw the same SVG.
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Scroller } from '../pieces';

export const SERIES = ['var(--dl-s1)', 'var(--dl-s2)', 'var(--dl-s3)'] as const;

export interface Scale {
  (v: number): number;
  domain: [number, number];
  range: [number, number];
}

export function linear(domain: [number, number], range: [number, number]): Scale {
  const [d0, d1] = domain;
  const [r0, r1] = range;
  const s = ((v: number) => r0 + ((v - d0) / (d1 - d0 || 1)) * (r1 - r0)) as Scale;
  s.domain = domain;
  s.range = range;
  return s;
}

const r1 = (n: number) => Math.round(n * 10) / 10;

/** An SVG path through points, skipping non-finite values. */
export function linePath(xs: ArrayLike<number>, ys: ArrayLike<number>, x: Scale, y: Scale): string {
  let d = '';
  let pen = false;
  for (let i = 0; i < xs.length; i++) {
    const vy = ys[i]!;
    if (!Number.isFinite(vy)) {
      pen = false;
      continue;
    }
    d += `${pen ? 'L' : 'M'}${r1(x(xs[i]!))} ${r1(y(vy))}`;
    pen = true;
  }
  return d;
}

/** A filled band between two series. */
export function bandPath(xs: ArrayLike<number>, lo: ArrayLike<number>, hi: ArrayLike<number>, x: Scale, y: Scale): string {
  let d = '';
  for (let i = 0; i < xs.length; i++) d += `${i ? 'L' : 'M'}${r1(x(xs[i]!))} ${r1(y(hi[i]!))}`;
  for (let i = xs.length - 1; i >= 0; i--) d += `L${r1(x(xs[i]!))} ${r1(y(lo[i]!))}`;
  return `${d}Z`;
}

export const PLOT = { w: 640, h: 360, ml: 64, mr: 24, mt: 24, mb: 52 } as const;

export function Axes({
  x,
  y,
  xTicks,
  yTicks,
  xLabel,
  yLabel,
  fmtX = String,
  fmtY = String,
}: {
  x: Scale;
  y: Scale;
  xTicks: number[];
  yTicks: number[];
  xLabel: string;
  yLabel: string;
  fmtX?: (v: number) => string;
  fmtY?: (v: number) => string;
}) {
  const [x0, x1] = x.range;
  const [y0, y1] = y.range;
  return (
    <g className="dl-axes">
      {yTicks.map((v) => (
        <g key={`y${v}`}>
          <line className="dl-grid" x1={x0} x2={x1} y1={r1(y(v))} y2={r1(y(v))} />
          <text className="dl-tick" x={x0 - 8} y={r1(y(v))} textAnchor="end" dominantBaseline="middle">
            {fmtY(v)}
          </text>
        </g>
      ))}
      {xTicks.map((v) => (
        <g key={`x${v}`}>
          <line className="dl-tickmark" x1={r1(x(v))} x2={r1(x(v))} y1={y0} y2={y0 + 5} />
          <text className="dl-tick" x={r1(x(v))} y={y0 + 18} textAnchor="middle">
            {fmtX(v)}
          </text>
        </g>
      ))}
      <path className="dl-axis" d={`M${x0} ${y1}V${y0}H${x1}`} />
      <text className="dl-axis-label" x={(x0 + x1) / 2} y={y0 + 42} textAnchor="middle">
        {xLabel}
      </text>
      <text className="dl-axis-label" transform={`translate(16 ${(y0 + y1) / 2}) rotate(-90)`} textAnchor="middle">
        {yLabel}
      </text>
    </g>
  );
}

/**
 * The frame of every figure: an engraved plate number, the chart, a caption, an optional "simulated" stamp, and the
 * numbers behind it in a table a reader can open.
 */
export function Figure({
  n,
  title,
  caption,
  simulated = false,
  table,
  children,
  className = '',
}: {
  n: number | string;
  title: string;
  caption: ReactNode;
  simulated?: boolean;
  table?: { head: string[]; rows: (string | number)[][] };
  children: ReactNode;
  className?: string;
}) {
  const { t } = useTranslation('c-deeplink');
  return (
    <figure className={`dl-figure dl-rise ${className}`.trim()}>
      <div className="dl-figure-head">
        <span className="dl-sc">{t('figure.label', { defaultValue: 'Fig. {{n}}', n })}</span>
        <span className="dl-figure-title">{title}</span>
        {simulated ? <span className="dl-stamp">{t('figure.simulated', { defaultValue: 'Simulated data' })}</span> : null}
      </div>
      <Scroller className="dl-figure-body" label={t('figure.scroll', { defaultValue: '{{title}}: the chart scrolls sideways', title })}>
        {children}
      </Scroller>
      <figcaption className="dl-figure-caption">{caption}</figcaption>
      {table ? (
        <details className="dl-figure-data">
          <summary>{t('figure.data', { defaultValue: 'The numbers behind this figure' })}</summary>
          <div className="dl-table-wrap">
            <table className="dl-table">
              <thead>
                <tr>
                  {table.head.map((h) => (
                    <th key={h} scope="col">
                      {h}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {table.rows.map((row, i) => (
                  <tr key={i}>
                    {row.map((c, j) => (j === 0 ? <th key={j} scope="row">{c}</th> : <td key={j}>{c}</td>))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </details>
      ) : null}
    </figure>
  );
}

/** A legend for two or more series: a short line in the series colour (and dash), then its name in ink. */
export function Legend({ items }: { items: { label: string; color: string; dash?: string }[] }) {
  return (
    <ul className="dl-legend">
      {items.map((it) => (
        <li key={it.label}>
          <svg width="28" height="10" aria-hidden="true" focusable="false">
            <line x1="1" x2="27" y1="5" y2="5" stroke={it.color} strokeWidth="2.5" strokeDasharray={it.dash} />
          </svg>
          {it.label}
        </li>
      ))}
    </ul>
  );
}
