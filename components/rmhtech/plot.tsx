/**
 * A small SVG plot for the figures the Adaptive Intelligence pages compute: hairline axes with ticks and units, any
 * number of series, vertical and horizontal guides, and labelled points. Colours come from the page's variable group
 * (`--plot-line`, `--plot-axis`, `--plot-text`, `--plot-grid`), so a dark page and a light page draw the same plot.
 * The viewBox is about as wide as the plot is drawn, so text stays near its stated size.
 */
import { useId } from 'react';
import type { ReactNode } from 'react';

export interface PlotSeries {
  x: readonly number[];
  y: readonly number[];
  /** A CSS colour or `var(...)`; default is the page's line colour. */
  stroke?: string;
  width?: number;
  dash?: string;
  /** Filled under the line down to the x axis. */
  area?: boolean;
  /** Draws dots instead of a line. */
  dots?: boolean;
}

export interface PlotMark {
  x: number;
  y: number;
  label?: string;
  /** Which way the label sits from the point. */
  at?: 'above' | 'below' | 'start' | 'end';
  hollow?: boolean;
}

export interface PlotProps {
  width?: number;
  height?: number;
  xDomain: readonly [number, number];
  yDomain: readonly [number, number];
  xTicks: readonly number[];
  yTicks: readonly number[];
  xLabel: string;
  yLabel: string;
  /** Tick text; default is the number. */
  xFormat?: (v: number) => string;
  yFormat?: (v: number) => string;
  series: readonly PlotSeries[];
  vLines?: readonly { x: number; label?: string }[];
  hLines?: readonly { y: number; label?: string; dash?: string }[];
  marks?: readonly PlotMark[];
  /** The text alternative: what the plot shows, in a sentence. */
  label: string;
  className?: string;
  children?: ReactNode;
}

const M = { l: 60, r: 12, t: 12, b: 44 };
const f = (n: number) => Math.round(n * 10) / 10;

export function Plot({
  width = 520,
  height = 240,
  xDomain,
  yDomain,
  xTicks,
  yTicks,
  xLabel,
  yLabel,
  xFormat = String,
  yFormat = String,
  series,
  vLines = [],
  hLines = [],
  marks = [],
  label,
  className = '',
  children,
}: PlotProps) {
  const X = (v: number) => M.l + ((v - xDomain[0]) / (xDomain[1] - xDomain[0])) * (width - M.l - M.r);
  const Y = (v: number) => height - M.b - ((v - yDomain[0]) / (yDomain[1] - yDomain[0])) * (height - M.t - M.b);
  const base = Y(yDomain[0]);
  const clip = `clip-${useId().replace(/:/g, '')}`;
  return (
    <svg
      className={`ai-plot ${className}`.trim()}
      viewBox={`0 0 ${width} ${height}`}
      role="img"
      aria-label={label}
      focusable="false"
    >
      <g className="ai-plot-grid" aria-hidden="true">
        {yTicks.map((v) => (
          <line key={`gy${v}`} x1={M.l} x2={width - M.r} y1={f(Y(v))} y2={f(Y(v))} />
        ))}
      </g>
      <g className="ai-plot-axis" aria-hidden="true">
        <line x1={M.l} x2={width - M.r} y1={base} y2={base} />
        <line x1={M.l} x2={M.l} y1={M.t} y2={base} />
        {xTicks.map((v) => (
          <g key={`x${v}`}>
            <line x1={f(X(v))} x2={f(X(v))} y1={base} y2={base + 4} />
            <text x={f(X(v))} y={base + 16} textAnchor="middle">
              {xFormat(v)}
            </text>
          </g>
        ))}
        {yTicks.map((v) => (
          <g key={`y${v}`}>
            <line x1={M.l - 4} x2={M.l} y1={f(Y(v))} y2={f(Y(v))} />
            <text x={M.l - 8} y={f(Y(v)) + 4} textAnchor="end">
              {yFormat(v)}
            </text>
          </g>
        ))}
        <text className="ai-plot-unit" x={(M.l + width - M.r) / 2} y={height - 4} textAnchor="middle">
          {xLabel}
        </text>
        <text
          className="ai-plot-unit"
          transform={`translate(11 ${(M.t + base) / 2}) rotate(-90)`}
          textAnchor="middle"
        >
          {yLabel}
        </text>
      </g>
      {hLines.map((h) => (
        <g key={`h${h.y}`} className="ai-plot-guide" aria-hidden="true">
          <line x1={M.l} x2={width - M.r} y1={f(Y(h.y))} y2={f(Y(h.y))} strokeDasharray={h.dash ?? '4 4'} />
          {h.label ? (
            <text x={width - M.r - 2} y={f(Y(h.y)) - 4} textAnchor="end">
              {h.label}
            </text>
          ) : null}
        </g>
      ))}
      {vLines.map((v) => (
        <g key={`v${v.x}`} className="ai-plot-guide" aria-hidden="true">
          <line x1={f(X(v.x))} x2={f(X(v.x))} y1={M.t} y2={base} strokeDasharray="4 4" />
          {v.label ? (
            <text x={f(X(v.x)) + 4} y={M.t + 10}>
              {v.label}
            </text>
          ) : null}
        </g>
      ))}
      <clipPath id={clip}>
        <rect x={M.l} y={M.t - 2} width={width - M.l - M.r + 2} height={height - M.t - M.b + 4} />
      </clipPath>
      {series.map((s, i) => {
        const pts = s.x.map((x, k) => `${f(X(x))} ${f(Y(s.y[k]!))}`);
        if (s.dots)
          return (
            <g key={i} className="ai-plot-dots" fill={s.stroke ?? 'var(--plot-line)'}>
              {s.x.map((x, k) => (
                <circle key={k} cx={f(X(x))} cy={f(Y(s.y[k]!))} r={3} />
              ))}
            </g>
          );
        const d = `M${pts.join('L')}`;
        return (
          <g key={i} clipPath={`url(#${clip})`}>
            {s.area ? (
              <path
                className="ai-plot-area"
                d={`${d}L${f(X(s.x[s.x.length - 1]!))} ${base}L${f(X(s.x[0]!))} ${base}Z`}
                fill={s.stroke ?? 'var(--plot-line)'}
              />
            ) : null}
            <path
              className="ai-plot-line"
              d={d}
              stroke={s.stroke ?? 'var(--plot-line)'}
              strokeWidth={s.width ?? 1.75}
              strokeDasharray={s.dash}
            />
          </g>
        );
      })}
      {marks.map((m, i) => {
        const dx = m.at === 'start' ? -9 : m.at === 'end' ? 9 : 0;
        const dy = m.at === 'below' ? 17 : m.at === 'start' || m.at === 'end' ? 4 : -9;
        return (
          <g key={i} className="ai-plot-mark">
            <circle cx={f(X(m.x))} cy={f(Y(m.y))} r={4.5} className={m.hollow ? 'is-hollow' : undefined} />
            {m.label ? (
              <text
                x={f(X(m.x)) + dx}
                y={f(Y(m.y)) + dy}
                textAnchor={m.at === 'start' ? 'end' : m.at === 'end' ? 'start' : 'middle'}
              >
                {m.label}
              </text>
            ) : null}
          </g>
        );
      })}
      {children}
    </svg>
  );
}

/** Maps a data series to the plot's own x and y arrays for a set of numbers sampled at fixed steps. */
export const stepsOf = (n: number, dt: number) => Array.from({ length: n }, (_, i) => i * dt);
