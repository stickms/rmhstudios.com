/**
 * Every figure on the site, each computed from the formula or simulation it illustrates (components/deeplink/math).
 * Simulated data carries the "Simulated data" stamp on the figure itself.
 */
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { mulberry32 } from '@/lib/core/rng';
import { wolpawBits } from '../math/itr';
import { aliasFrequency, medianNoise, syntheticTrace, thresholdCrossings } from '../math/signal';
import { chanceThreshold, wilson } from '../math/stats';
import { kalmanDemo, randomUnits, simulateSession } from '../math/kalman';
import type { DriftResult } from '../math/kalman';
import { Axes, Figure, Legend, PLOT, SERIES, bandPath, linePath, linear } from './plot';

const { w: W, h: H, ml, mr, mt, mb } = PLOT;
const fx = (d: [number, number]) => linear(d, [ml, W - mr]);
const fy = (d: [number, number]) => linear(d, [H - mb, mt]);
const pct = (v: number) => `${Math.round(v * 100)}%`;

/* ── ITR ─────────────────────────────────────────────────────────────────── */

export function ItrFigure({ n }: { n: number | string }) {
  const { t } = useTranslation('c-deeplink');
  const targets = [2, 4, 36];
  const x = fx([0, 1]);
  const y = fy([0, 5.5]);
  const curves = targets.map((N) => {
    const ps = Array.from({ length: 101 }, (_, i) => i / 100);
    return { N, ps, bs: ps.map((p) => (p < 1 / N ? Number.NaN : wolpawBits(N, p))) };
  });
  const rows = [0.5, 0.7, 0.8, 0.9, 0.95, 1].map((p) => [pct(p), ...targets.map((N) => wolpawBits(N, p).toFixed(2))]);
  return (
    <Figure
      n={n}
      title={t('fig.itr.title', { defaultValue: 'Bits per selection against accuracy' })}
      caption={t('fig.itr.caption', {
        defaultValue:
          'Wolpaw’s B for 2, 4 and 36 targets, each curve starting at chance (1/N). A 36-target speller at 90% accuracy carries about 4.19 bits per selection; a binary choice at 90% carries 0.53. The curves assume equiprobable targets and errors spread evenly, which real interfaces rarely satisfy.',
      })}
      table={{ head: [t('fig.itr.col-p', { defaultValue: 'Accuracy P' }), 'N = 2', 'N = 4', 'N = 36'], rows }}
    >
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t('fig.itr.title', { defaultValue: 'Bits per selection against accuracy' })}>
        <Axes
          x={x}
          y={y}
          xTicks={[0, 0.25, 0.5, 0.75, 1]}
          yTicks={[0, 1, 2, 3, 4, 5]}
          fmtX={pct}
          xLabel={t('fig.itr.x', { defaultValue: 'Accuracy P' })}
          yLabel={t('fig.itr.y', { defaultValue: 'Bits per selection B' })}
        />
        {curves.map((c, i) => (
          <g key={c.N}>
            <path className="dl-trace dl-series" d={linePath(c.ps, c.bs, x, y)} stroke={SERIES[i]} />
            <circle cx={x(1 / c.N)} cy={y(0)} r="4" fill={SERIES[i]} />
            <text className="dl-direct" x={x(1) - 6} y={y(Math.log2(c.N)) - 8} textAnchor="end">
              N = {c.N}
            </text>
          </g>
        ))}
      </svg>
      <Legend items={targets.map((N, i) => ({ label: `N = ${N}`, color: SERIES[i]! }))} />
    </Figure>
  );
}

/* ── the engraved oscilloscope ───────────────────────────────────────────── */

export function OscilloscopeFigure({ n, seed = 11 }: { n: number | string; seed?: number }) {
  const { t } = useTranslation('c-deeplink');
  const tr = useMemo(() => syntheticTrace(seed, 0.12), [seed]);
  const sigma = medianNoise(tr.samples);
  const thr = -4 * sigma;
  const found = thresholdCrossings(tr.samples, thr, Math.round(0.001 * tr.fs));
  const ms = Array.from(tr.samples, (_, i) => (i / tr.fs) * 1000);
  const x = fx([0, 120]);
  const y = fy([-130, 70]);
  // Every second sample is plenty at this width.
  const xs = ms.filter((_, i) => i % 2 === 0);
  const ys = Array.from(tr.samples).filter((_, i) => i % 2 === 0);
  const hits = found.filter((i) => tr.spikes.some((s) => Math.abs(s - i) < 30)).length;
  return (
    <Figure
      n={n}
      simulated
      className="dl-figure-scope"
      title={t('fig.scope.title', { defaultValue: 'Threshold crossings on a spike-band trace' })}
      caption={t('fig.scope.caption', {
        defaultValue:
          '120 ms of a synthetic trace sampled at 30 kHz: Gaussian noise plus two units with different waveforms. The dashed line is −4σ, with σ estimated as median(|x|)/0.6745 (Quiroga et al. 2004). Here σ = {{sigma}} µV; {{found}} crossings, {{hits}} of them on a true spike, out of {{spikes}} true spikes.',
        sigma: sigma.toFixed(1),
        found: found.length,
        hits,
        spikes: tr.spikes.length,
      })}
    >
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t('fig.scope.title', { defaultValue: 'Threshold crossings on a spike-band trace' })}>
        <Axes
          x={x}
          y={y}
          xTicks={[0, 20, 40, 60, 80, 100, 120]}
          yTicks={[-120, -80, -40, 0, 40]}
          xLabel={t('fig.scope.x', { defaultValue: 'Time (ms)' })}
          yLabel={t('fig.scope.y', { defaultValue: 'Voltage (µV)' })}
        />
        <path className="dl-trace dl-series dl-series-thin" d={linePath(xs, ys, x, y)} stroke="var(--dl-ink)" />
        <line className="dl-ref" x1={ml} x2={W - mr} y1={y(thr)} y2={y(thr)} stroke={SERIES[1]} />
        <text className="dl-direct" x={W - mr - 4} y={y(thr) + 16} textAnchor="end">
          −4σ
        </text>
        {found.map((i) => (
          <path key={i} d={`M${x(ms[i]!)} ${mt}v12`} stroke={SERIES[2]} strokeWidth="2.5" />
        ))}
      </svg>
    </Figure>
  );
}

/* ── aliasing ────────────────────────────────────────────────────────────── */

export function AliasFigure({ n }: { n: number | string }) {
  const { t } = useTranslation('c-deeplink');
  const f = 9000;
  const fs = 12000;
  const fa = aliasFrequency(f, fs);
  const x = fx([0, 1]);
  const y = fy([-1.3, 1.3]);
  const ts = Array.from({ length: 600 }, (_, i) => i / 599);
  // One millisecond of signal.
  const tone = ts.map((u) => Math.sin(2 * Math.PI * f * u * 1e-3));
  const alias = ts.map((u) => Math.sin(2 * Math.PI * -fa * u * 1e-3));
  const samples = Array.from({ length: Math.floor(fs / 1000) + 1 }, (_, k) => k / (fs / 1000));
  return (
    <Figure
      n={n}
      title={t('fig.alias.title', { defaultValue: 'A 9 kHz tone sampled at 12 kHz' })}
      caption={t('fig.alias.caption', {
        defaultValue:
          'Sampled below twice its frequency, a 9 kHz tone (thin line) produces the same samples (dots) as a {{fa}} kHz tone (thick line). After sampling the two cannot be told apart, which is why the anti-aliasing filter comes before the converter, not after.',
        fa: (fa / 1000).toFixed(0),
      })}
    >
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t('fig.alias.title', { defaultValue: 'A 9 kHz tone sampled at 12 kHz' })}>
        <Axes
          x={x}
          y={y}
          xTicks={[0, 0.25, 0.5, 0.75, 1]}
          yTicks={[-1, 0, 1]}
          xLabel={t('fig.alias.x', { defaultValue: 'Time (ms)' })}
          yLabel={t('fig.alias.y', { defaultValue: 'Amplitude' })}
        />
        <path className="dl-series dl-series-thin" d={linePath(ts, tone, x, y)} stroke={SERIES[0]} />
        <path className="dl-trace dl-series" d={linePath(ts, alias, x, y)} stroke={SERIES[1]} />
        {samples.map((u) => (
          <circle key={u} cx={x(u)} cy={y(Math.sin(2 * Math.PI * f * u * 1e-3))} r="5" fill="var(--dl-ink)" stroke="var(--dl-vellum)" strokeWidth="2" />
        ))}
      </svg>
      <Legend
        items={[
          { label: t('fig.alias.tone', { defaultValue: '9 kHz tone' }), color: SERIES[0] },
          { label: t('fig.alias.alias', { defaultValue: 'Its alias, {{fa}} kHz', fa: (fa / 1000).toFixed(0) }), color: SERIES[1] },
        ]}
      />
    </Figure>
  );
}

/* ── the Kalman decoder ──────────────────────────────────────────────────── */

export function KalmanFigure({ n, units = 32 }: { n: number | string; units?: number }) {
  const { t } = useTranslation('c-deeplink');
  const demo = useMemo(() => kalmanDemo(3, units), [units]);
  const secs = 24;
  const k = Math.round(secs / demo.dt);
  const ts = Array.from({ length: k }, (_, i) => i * demo.dt);
  const x = fx([0, secs]);
  const y = fy([-1.4, 1.4]);
  return (
    <Figure
      n={n}
      simulated
      title={t('fig.kalman.title', { defaultValue: 'A Kalman decoder on a simulated population' })}
      caption={t('fig.kalman.caption', {
        defaultValue:
          '{{units}} cosine-tuned units with Poisson counts in 100 ms bins. The decoder was fitted by least squares on 3 minutes and tested on the next minute: R² = {{r2}} for velocity, averaged over both axes. Shown: 24 s of the test minute, x-velocity only.',
        units,
        r2: demo.r2.toFixed(2),
      })}
    >
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t('fig.kalman.title', { defaultValue: 'A Kalman decoder on a simulated population' })}>
        <Axes
          x={x}
          y={y}
          xTicks={[0, 6, 12, 18, 24]}
          yTicks={[-1, 0, 1]}
          xLabel={t('fig.kalman.x', { defaultValue: 'Time in the test minute (s)' })}
          yLabel={t('fig.kalman.y', { defaultValue: 'x-velocity (a.u.)' })}
        />
        <path className="dl-series" d={linePath(ts, demo.truth.subarray(0, k), x, y)} stroke="var(--dl-ink)" strokeDasharray="5 4" />
        <path className="dl-trace dl-series" d={linePath(ts, demo.decoded.subarray(0, k), x, y)} stroke={SERIES[0]} />
      </svg>
      <Legend
        items={[
          { label: t('fig.kalman.truth', { defaultValue: 'Intended velocity' }), color: 'var(--dl-ink)', dash: '5 4' },
          { label: t('fig.kalman.decoded', { defaultValue: 'Decoded' }), color: SERIES[0] },
        ]}
      />
    </Figure>
  );
}

/* ── drift and recalibration ─────────────────────────────────────────────── */

export function DriftFigure({ n, result }: { n: number | string; result: DriftResult }) {
  const { t } = useTranslation('c-deeplink');
  const days = result.fixed.map((_, i) => i + 1);
  const x = fx([1, days.length]);
  const y = fy([-0.1, 0.9]);
  const series = [
    { key: 'recal', label: t('fig.drift.recal', { defaultValue: 'Refitted each day' }), color: SERIES[0], data: result.recalibrated },
    { key: 'fixed', label: t('fig.drift.fixed', { defaultValue: 'Fixed after day 1' }), color: SERIES[1], data: result.fixed },
  ];
  return (
    <Figure
      n={n}
      simulated
      title={t('fig.drift.title', { defaultValue: 'Decoder accuracy over ten simulated days' })}
      caption={t('fig.drift.caption', {
        defaultValue:
          'Mean R² over {{seeds}} simulated populations with 95% t intervals (bands). Each night preferred directions random-walk by {{drift}}° (s.d.) and {{turnover}}% of units are replaced. The drift model is an assumption, not a measurement.',
        seeds: result.protocol.seeds,
        drift: result.protocol.pdDriftDeg,
        turnover: Math.round(result.protocol.turnover * 100),
      })}
      table={{
        head: [t('fig.drift.col-day', { defaultValue: 'Day' }), series[0]!.label, series[1]!.label],
        rows: days.map((d, i) => [
          d,
          `${result.recalibrated[i]!.mean.toFixed(2)} [${result.recalibrated[i]!.lo.toFixed(2)}, ${result.recalibrated[i]!.hi.toFixed(2)}]`,
          `${result.fixed[i]!.mean.toFixed(2)} [${result.fixed[i]!.lo.toFixed(2)}, ${result.fixed[i]!.hi.toFixed(2)}]`,
        ]),
      }}
    >
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t('fig.drift.title', { defaultValue: 'Decoder accuracy over ten simulated days' })}>
        <Axes
          x={x}
          y={y}
          xTicks={days}
          yTicks={[0, 0.2, 0.4, 0.6, 0.8]}
          fmtY={(v) => v.toFixed(1)}
          xLabel={t('fig.drift.x', { defaultValue: 'Day' })}
          yLabel={t('fig.drift.y', { defaultValue: 'Velocity R² (held-out)' })}
        />
        {series.map((s) => (
          <g key={s.key}>
            <path
              d={bandPath(days, s.data.map((v) => v.lo), s.data.map((v) => v.hi), x, y)}
              fill={s.color}
              opacity="0.16"
            />
            <path className="dl-trace dl-series" d={linePath(days, s.data.map((v) => v.mean), x, y)} stroke={s.color} />
            {s.data.map((v, i) => (
              <circle key={i} cx={x(i + 1)} cy={y(v.mean)} r="4" fill={s.color} stroke="var(--dl-vellum)" strokeWidth="2" />
            ))}
            <text className="dl-direct" x={x(days.length) - 6} y={y(s.data[s.data.length - 1]!.mean) - 12} textAnchor="end">
              {s.label}
            </text>
          </g>
        ))}
      </svg>
      <Legend items={series.map((s) => ({ label: s.label, color: s.color }))} />
    </Figure>
  );
}

/* ── chance levels ───────────────────────────────────────────────────────── */

export function ChanceFigure({ n }: { n: number | string }) {
  const { t } = useTranslation('c-deeplink');
  const ns = [10, 20, 30, 40, 60, 80, 100, 150, 200, 300, 400, 600, 800, 1000];
  const classes = [2, 4];
  const lx = (v: number) => Math.log10(v);
  const x = fx([1, 3]);
  const y = fy([0.2, 1]);
  const lines = classes.map((c) => ns.map((k) => chanceThreshold(k, c)));
  return (
    <Figure
      n={n}
      title={t('fig.chance.title', { defaultValue: 'The accuracy that beats chance depends on the number of trials' })}
      caption={t('fig.chance.caption', {
        defaultValue:
          'The smallest accuracy significant at p < 0.05 under a binomial test, for balanced two- and four-class problems (Combrisson & Jerbi 2015). With 40 test trials a two-class decoder needs 65%, not 50%, before it can be said to beat chance.',
      })}
      table={{
        head: [t('fig.chance.col-n', { defaultValue: 'Test trials' }), '2 classes', '4 classes'],
        rows: ns.map((k, i) => [k, pct(lines[0]![i]!), pct(lines[1]![i]!)]),
      }}
    >
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t('fig.chance.title', { defaultValue: 'The accuracy that beats chance depends on the number of trials' })}>
        <Axes
          x={x}
          y={y}
          xTicks={[1, 2, 3]}
          yTicks={[0.25, 0.5, 0.75, 1]}
          fmtX={(v) => String(10 ** v)}
          fmtY={pct}
          xLabel={t('fig.chance.x', { defaultValue: 'Test trials (log scale)' })}
          yLabel={t('fig.chance.y', { defaultValue: 'Accuracy needed' })}
        />
        {classes.map((c, i) => (
          <g key={c}>
            <line className="dl-ref" x1={ml} x2={W - mr} y1={y(1 / c)} y2={y(1 / c)} stroke={SERIES[i]} />
            <path className="dl-trace dl-series" d={linePath(ns.map(lx), lines[i]!, x, y)} stroke={SERIES[i]} />
            <text className="dl-direct" x={x(lx(1000)) - 4} y={y(lines[i]![ns.length - 1]!) - 10} textAnchor="end">
              {t('fig.chance.classes', { defaultValue: '{{c}} classes', c })}
            </text>
          </g>
        ))}
      </svg>
      <Legend
        items={classes.map((c, i) => ({ label: t('fig.chance.classes', { defaultValue: '{{c}} classes', c }), color: SERIES[i]! }))}
      />
    </Figure>
  );
}

/* ── interval width ──────────────────────────────────────────────────────── */

export function IntervalFigure({ n }: { n: number | string }) {
  const { t } = useTranslation('c-deeplink');
  const ns = [10, 20, 40, 60, 100, 150, 200, 300, 500, 1000];
  const x = fx([1, 3]);
  const y = fy([0.4, 1]);
  const lo = ns.map((k) => wilson(Math.round(0.8 * k), k).lo);
  const hi = ns.map((k) => wilson(Math.round(0.8 * k), k).hi);
  const lx = ns.map((v) => Math.log10(v));
  return (
    <Figure
      n={n}
      title={t('fig.interval.title', { defaultValue: 'How sure is “80% accurate”?' })}
      caption={t('fig.interval.caption', {
        defaultValue:
          'The 95% Wilson interval around an observed accuracy of 80%, by number of test trials. At 20 trials the data are consistent with anything from {{lo20}} to {{hi20}}; it takes hundreds of trials to pin the number to a few points (Varoquaux 2018 makes the same point for cross-validation).',
        lo20: pct(lo[1]!),
        hi20: pct(hi[1]!),
      })}
      table={{
        head: [t('fig.chance.col-n', { defaultValue: 'Test trials' }), t('fig.interval.col-ci', { defaultValue: '95% interval' })],
        rows: ns.map((k, i) => [k, `${pct(lo[i]!)} – ${pct(hi[i]!)}`]),
      }}
    >
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t('fig.interval.title', { defaultValue: 'How sure is “80% accurate”?' })}>
        <Axes
          x={x}
          y={y}
          xTicks={[1, 2, 3]}
          yTicks={[0.4, 0.6, 0.8, 1]}
          fmtX={(v) => String(10 ** v)}
          fmtY={pct}
          xLabel={t('fig.chance.x', { defaultValue: 'Test trials (log scale)' })}
          yLabel={t('fig.interval.y', { defaultValue: 'Accuracy' })}
        />
        <path d={bandPath(lx, lo, hi, x, y)} fill={SERIES[0]} opacity="0.18" />
        <path className="dl-trace dl-series" d={linePath(lx, lo, x, y)} stroke={SERIES[0]} />
        <path className="dl-trace dl-series" d={linePath(lx, hi, x, y)} stroke={SERIES[0]} />
        <line className="dl-ref" x1={ml} x2={W - mr} y1={y(0.8)} y2={y(0.8)} stroke="var(--dl-ink)" />
      </svg>
    </Figure>
  );
}

/* ── a raster, as marginalia ─────────────────────────────────────────────── */

/**
 * A spike raster from the simulated population, drawn as a manuscript's marginal decoration: each row a unit, each
 * tick a spike, units ordered by preferred direction, framed by a gilt border. Decorative and simulated, so it is
 * labelled as such and hidden from the accessibility tree; its figure caption says what it is.
 */
export function RasterMarginalia({ seed = 5, units = 28, seconds = 6 }: { seed?: number; units?: number; seconds?: number }) {
  const { t } = useTranslation('c-deeplink');
  const ticks = useMemo(() => {
    const rand = mulberry32(seed);
    const pop = randomUnits(rand, units).sort((a, b) => a.pd - b.pd);
    const dt = 0.05;
    const s = simulateSession(rand, pop, Math.round(seconds / dt), dt);
    let d = '';
    for (let u = 0; u < units; u++) {
      for (let b = 0; b < s.bins; b++) {
        const c = s.counts[u * s.bins + b]!;
        for (let k = 0; k < c; k++) {
          const tx = 12 + ((b + rand()) / s.bins) * 276;
          const ty = 14 + u * 10;
          d += `M${tx.toFixed(1)} ${ty}v7`;
        }
      }
    }
    return d;
  }, [seed, units, seconds]);
  return (
    <figure className="dl-marginalia">
      <svg viewBox={`0 0 300 ${units * 10 + 26}`} aria-hidden="true" focusable="false">
        <rect x="3" y="3" width="294" height={units * 10 + 20} fill="none" stroke="var(--dl-gilt)" strokeWidth="2" />
        <rect x="7" y="7" width="286" height={units * 10 + 12} fill="none" stroke="var(--dl-gilt)" strokeWidth="0.6" />
        <path d={ticks} stroke="var(--dl-ink)" strokeWidth="1.1" />
      </svg>
      <figcaption className="dl-marginalia-caption">
        {t('fig.raster.caption', {
          defaultValue: 'Marginalia: {{units}} simulated units over {{seconds}} s of reaching, ordered by preferred direction.',
          units,
          seconds,
        })}
      </figcaption>
    </figure>
  );
}
