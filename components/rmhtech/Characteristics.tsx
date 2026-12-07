/**
 * The live "Characteristics" panel of a datasheet: one slider (the model's input) and the curves recomputed from the
 * model's own integrator at every position. Nothing here is a canned path. The curves and the numbers that go with them
 * come from `lib/adaptive-intelligence/neuro.ts` and `neuro-sheet.ts`.
 */
import { useId, useMemo, useState } from 'react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Plot } from './plot';
import type { ModelId } from '@/lib/adaptive-intelligence/models';
import {
  IZHIKEVICH_KINDS,
  hhDtStudy,
  izhikevichTrace,
  lifRate,
  lifTrace,
  LIF_DEFAULTS,
} from '@/lib/adaptive-intelligence/neuro';
import {
  RATE_DEFAULTS,
  hhGates,
  hhGating,
  izhikevichPhase,
  rateFixedPoints,
  ratePhi,
  rateTrace,
  twoCompartmentRheobase,
  twoCompartmentRun,
} from '@/lib/adaptive-intelligence/neuro-sheet';

interface Spec {
  min: number;
  max: number;
  step: number;
  value: number;
  unit: string;
}

export const SLIDERS: Record<ModelId, Spec> = {
  lif: { min: 0.3, max: 2, step: 0.05, value: 0.8, unit: 'nA' },
  izhikevich: { min: 2, max: 20, step: 1, value: 10, unit: '' },
  'hodgkin-huxley': { min: 0, max: 20, step: 0.5, value: 10, unit: 'µA/cm²' },
  multicompartment: { min: 300, max: 1500, step: 25, value: 700, unit: 'pA' },
  rate: { min: -10, max: 20, step: 0.5, value: 10, unit: '' },
};

const range = (a: number, b: number, n: number) => Array.from({ length: n + 1 }, (_, i) => a + ((b - a) * i) / n);
const fmt = (v: number) => String(Math.round(v * 100) / 100);

function Fig({ n, title, children, note }: { n: string; title: string; children: ReactNode; note?: ReactNode }) {
  return (
    <figure className="ai-fig">
      <div className="ai-fig-plot">{children}</div>
      <figcaption>
        <span className="ai-fig-n">{n}</span> {title}
        {note ? <span className="ai-fig-note"> {note}</span> : null}
      </figcaption>
    </figure>
  );
}

export function Characteristics({ id }: { id: ModelId }) {
  const { t } = useTranslation('c-rmhtech');
  const spec = SLIDERS[id];
  const [x, setX] = useState(spec.value);
  const sid = useId();
  const time = t('chars.time', { defaultValue: 'time (ms)' });
  const volt = t('chars.volt', { defaultValue: 'V (mV)' });

  const label: Record<ModelId, string> = {
    lif: t('chars.in.lif', { defaultValue: 'Input current I' }),
    izhikevich: t('chars.in.izh', { defaultValue: 'Input current I' }),
    'hodgkin-huxley': t('chars.in.hh', { defaultValue: 'Input current I' }),
    multicompartment: t('chars.in.mc', { defaultValue: 'Current into the dendrite' }),
    rate: t('chars.in.rate', { defaultValue: 'External input h' }),
  };

  return (
    <div className="ai-chars">
      <div className="ai-slider">
        <label htmlFor={sid}>{label[id]}</label>
        {/* ui-handrolled-ok: a range input in the datasheet's own style; the kit's slider is a pointer-dragged site control */}
        <input
          id={sid}
          type="range"
          min={spec.min}
          max={spec.max}
          step={spec.step}
          value={x}
          onChange={(e) => setX(Number(e.target.value))}
        />
        <output htmlFor={sid}>
          {fmt(x)} {spec.unit}
        </output>
      </div>
      <div className="ai-fig-grid">
        {id === 'lif' && <Lif x={x} time={time} volt={volt} />}
        {id === 'izhikevich' && <Izh x={x} time={time} volt={volt} />}
        {id === 'hodgkin-huxley' && <Hh x={x} time={time} volt={volt} />}
        {id === 'multicompartment' && <Mc x={x} time={time} volt={volt} />}
        {id === 'rate' && <Rate x={x} time={time} />}
      </div>
    </div>
  );
}

type P = { x: number; time: string; volt: string };

function Lif({ x, time, volt }: P) {
  const { t } = useTranslation('c-rmhtech');
  const tr = useMemo(() => lifTrace(x, 100, 0.1), [x]);
  const fi = useMemo(() => {
    const I = range(0, 2, 80);
    return { I, f: I.map((i) => lifRate(i)) };
  }, []);
  const rate = lifRate(x);
  return (
    <>
      <Fig
        n={t('chars.fig.1', { defaultValue: 'Fig. 1' })}
        title={t('chars.lif.v', { defaultValue: 'Membrane potential under constant input' })}
        note={`${tr.spikes.length} ${t('chars.spikes', { defaultValue: 'spikes in 100 ms' })}`}
      >
        <Plot
          xDomain={[0, 100]}
          yDomain={[-75, -45]}
          xTicks={[0, 20, 40, 60, 80, 100]}
          yTicks={[-70, -60, -50]}
          xLabel={time}
          yLabel={volt}
          series={[{ x: tr.t, y: tr.v }]}
          hLines={[{ y: LIF_DEFAULTS.vTh, label: 'V_th' }]}
          label={t('chars.lif.v.alt', {
            defaultValue: 'Membrane potential of the leaky integrate-and-fire neuron at the chosen input current.',
          })}
        />
      </Fig>
      <Fig
        n={t('chars.fig.2', { defaultValue: 'Fig. 2' })}
        title={t('chars.lif.fi', { defaultValue: 'Firing rate against input current' })}
        note={`${Math.round(rate)} Hz`}
      >
        <Plot
          xDomain={[0, 2]}
          yDomain={[0, 160]}
          xTicks={[0, 0.5, 1, 1.5, 2]}
          yTicks={[0, 40, 80, 120, 160]}
          xLabel={t('chars.lif.fi.x', { defaultValue: 'input current (nA)' })}
          yLabel={t('chars.rate', { defaultValue: 'rate (Hz)' })}
          series={[{ x: fi.I, y: fi.f }]}
          vLines={[{ x: 0.5, label: t('chars.rheobase', { defaultValue: 'rheobase' }) }]}
          marks={[{ x, y: rate, label: `${Math.round(rate)} Hz`, at: 'start' }]}
          label={t('chars.lif.fi.alt', {
            defaultValue:
              'Firing rate against input current: zero below 0.5 nA, then rising and bending over, with a marker at the chosen current.',
          })}
        />
      </Fig>
    </>
  );
}

function Izh({ x, time, volt }: P) {
  const { t } = useTranslation('c-rmhtech');
  const names = {
    rs: t('chars.izh.rs', { defaultValue: 'Regular spiking' }),
    ib: t('chars.izh.ib', { defaultValue: 'Intrinsic bursting' }),
    ch: t('chars.izh.ch', { defaultValue: 'Chattering' }),
    fs: t('chars.izh.fs', { defaultValue: 'Fast spiking' }),
  };
  const runs = useMemo(() => IZHIKEVICH_KINDS.map((k) => ({ k, tr: izhikevichTrace(k, x, 200) })), [x]);
  const ph = useMemo(() => izhikevichPhase(IZHIKEVICH_KINDS[0]!, x, 200), [x]);
  const clip = (pts: readonly (readonly [number, number])[]) => pts.filter((p) => p[1] >= -25 && p[1] <= 45);
  const vn = clip(ph.vNullcline);
  const un = clip(ph.uNullcline);
  return (
    <>
      {runs.map(({ k, tr }, i) => (
        <Fig key={k.id} n={`${t('chars.fig', { defaultValue: 'Fig.' })} ${i + 1}`} title={names[k.id]}>
          <Plot
            width={420}
            height={190}
            xDomain={[0, 200]}
            yDomain={[-80, 40]}
            xTicks={[0, 100, 200]}
            yTicks={[-80, -40, 0, 40]}
            xLabel={time}
            yLabel={volt}
            series={[{ x: tr.t, y: tr.v, width: 1.4 }]}
            label={t('chars.izh.alt', {
              defaultValue: 'Voltage trace of the Izhikevich model with the {{name}} parameter set.',
              name: names[k.id],
            })}
          />
        </Fig>
      ))}
      <Fig
        n={`${t('chars.fig', { defaultValue: 'Fig.' })} 5`}
        title={t('chars.izh.phase', { defaultValue: 'Phase plane, regular spiking' })}
        note={t('chars.izh.phase.note', { defaultValue: 'Trajectory and the two nullclines.' })}
      >
        <Plot
          width={420}
          height={260}
          xDomain={[-80, 40]}
          yDomain={[-25, 45]}
          xTicks={[-80, -40, 0, 40]}
          yTicks={[-20, 0, 20, 40]}
          xLabel="v (mV)"
          yLabel="u"
          series={[
            { x: ph.v, y: ph.u, width: 1.2 },
            { x: vn.map((p) => p[0]), y: vn.map((p) => p[1]), stroke: 'var(--plot-b)', dash: '5 3' },
            { x: un.map((p) => p[0]), y: un.map((p) => p[1]), stroke: 'var(--plot-b)', dash: '1 3' },
          ]}
          label={t('chars.izh.phase.alt', {
            defaultValue:
              'The v–u phase plane of the Izhikevich model: the looping trajectory of a regularly spiking cell, the parabolic v-nullcline and the straight u-nullcline.',
          })}
        />
      </Fig>
    </>
  );
}

function Hh({ x, time, volt }: P) {
  const { t } = useTranslation('c-rmhtech');
  const g = useMemo(() => hhGates(x, 40, 0.025), [x]);
  const ss = useMemo(() => {
    const v = range(-80, 40, 120);
    const rows = v.map(hhGating);
    return { v, m: rows.map((r) => r.mInf), h: rows.map((r) => r.hInf), n: rows.map((r) => r.nInf) };
  }, []);
  const study = useMemo(() => hhDtStudy([0.2, 0.1, 0.05, 0.025, 0.01]), []);
  const lg = (v: number) => Math.log10(Math.max(v, 1e-6));
  const dtX = study.points.map((p) => lg(p.dt));
  return (
    <>
      <Fig
        n={`${t('chars.fig', { defaultValue: 'Fig.' })} 1`}
        title={t('chars.hh.v', { defaultValue: 'Membrane potential' })}
        note={`${g.spikes.length} ${t('chars.spikes.40', { defaultValue: 'spikes in 40 ms' })}`}
      >
        <Plot
          xDomain={[0, 40]}
          yDomain={[-80, 40]}
          xTicks={[0, 10, 20, 30, 40]}
          yTicks={[-80, -40, 0, 40]}
          xLabel={time}
          yLabel={volt}
          series={[{ x: g.t, y: g.v }]}
          label={t('chars.hh.v.alt', {
            defaultValue: 'Action potentials of the Hodgkin–Huxley model at the chosen current.',
          })}
        />
      </Fig>
      <Fig
        n={`${t('chars.fig', { defaultValue: 'Fig.' })} 2`}
        title={t('chars.hh.gates', { defaultValue: 'Gating variables m, h and n' })}
      >
        <Plot
          xDomain={[0, 40]}
          yDomain={[0, 1]}
          xTicks={[0, 10, 20, 30, 40]}
          yTicks={[0, 0.5, 1]}
          xLabel={time}
          yLabel={t('chars.open', { defaultValue: 'open fraction' })}
          series={[
            { x: g.t, y: g.m, stroke: 'var(--plot-line)' },
            { x: g.t, y: g.h, stroke: 'var(--plot-b)' },
            { x: g.t, y: g.n, stroke: 'var(--plot-c)', dash: '5 3' },
          ]}
          label={t('chars.hh.gates.alt', {
            defaultValue:
              'The three gating variables over time: m rises and falls fastest, n follows slowly, and h dips during each spike.',
          })}
        />
        <p className="ai-key">
          <i style={{ background: 'var(--plot-line)' }} /> m <i style={{ background: 'var(--plot-b)' }} /> h{' '}
          <i style={{ background: 'var(--plot-c)' }} /> n
        </p>
      </Fig>
      <Fig
        n={`${t('chars.fig', { defaultValue: 'Fig.' })} 3`}
        title={t('chars.hh.ss', { defaultValue: 'Steady-state gating against voltage' })}
      >
        <Plot
          xDomain={[-80, 40]}
          yDomain={[0, 1]}
          xTicks={[-80, -40, 0, 40]}
          yTicks={[0, 0.5, 1]}
          xLabel={volt}
          yLabel="x∞"
          series={[
            { x: ss.v, y: ss.m, stroke: 'var(--plot-line)' },
            { x: ss.v, y: ss.h, stroke: 'var(--plot-b)' },
            { x: ss.v, y: ss.n, stroke: 'var(--plot-c)', dash: '5 3' },
          ]}
          label={t('chars.hh.ss.alt', {
            defaultValue:
              'Steady-state values of m, h and n against membrane potential: m and n rise with depolarisation, h falls.',
          })}
        />
      </Fig>
      <Fig
        n={`${t('chars.fig', { defaultValue: 'Fig.' })} 4`}
        title={t('chars.hh.dt', { defaultValue: 'Time-step study' })}
        note={t('chars.hh.dt.note', {
          defaultValue: 'First-spike error against step, Euler and RK4, against RK4 at 0.001 ms.',
        })}
      >
        <Plot
          xDomain={[-2.1, -0.6]}
          yDomain={[-6, 0]}
          xTicks={[-2, -1.6, -1.3, -1]}
          yTicks={[-6, -4, -2, 0]}
          xFormat={(v) => String(Number((10 ** v).toFixed(3)))}
          yFormat={(v) => `1e${v}`}
          xLabel="dt (ms)"
          yLabel={t('chars.err', { defaultValue: 'error (ms)' })}
          series={[
            { x: dtX, y: study.points.map((p) => lg(p.euler)), stroke: 'var(--plot-line)' },
            { x: dtX, y: study.points.map((p) => lg(p.rk4)), stroke: 'var(--plot-b)', dash: '5 3' },
          ]}
          label={t('chars.hh.dt.alt', {
            defaultValue:
              'Error in the first spike time against time step on log axes: forward Euler falls linearly with the step, RK4 falls much faster.',
          })}
        />
        <p className="ai-key">
          <i style={{ background: 'var(--plot-line)' }} /> Euler <i style={{ background: 'var(--plot-b)' }} /> RK4
        </p>
      </Fig>
    </>
  );
}

function Mc({ x, time, volt }: P) {
  const { t } = useTranslation('c-rmhtech');
  const run = useMemo(() => twoCompartmentRun(x, 100), [x]);
  const rheo = twoCompartmentRheobase();
  return (
    <>
      <Fig
        n={`${t('chars.fig', { defaultValue: 'Fig.' })} 1`}
        title={t('chars.mc.v', { defaultValue: 'Soma and dendrite' })}
        note={`${run.spikes.length} ${t('chars.spikes', { defaultValue: 'spikes in 100 ms' })}`}
      >
        <Plot
          xDomain={[0, 100]}
          yDomain={[-74, -44]}
          xTicks={[0, 20, 40, 60, 80, 100]}
          yTicks={[-70, -60, -50]}
          xLabel={time}
          yLabel={volt}
          series={[
            { x: run.t, y: run.dendrite, stroke: 'var(--plot-b)', dash: '5 3' },
            { x: run.t, y: run.soma },
          ]}
          label={t('chars.mc.v.alt', {
            defaultValue:
              'Membrane potential of the soma, which spikes, and of the dendrite, which charges first and smoothly, under the chosen dendritic current.',
          })}
        />
        <p className="ai-key">
          <i style={{ background: 'var(--plot-line)' }} /> {t('chars.soma', { defaultValue: 'soma' })}{' '}
          <i style={{ background: 'var(--plot-b)' }} /> {t('chars.dend', { defaultValue: 'dendrite' })}
        </p>
      </Fig>
      <Fig
        n={`${t('chars.fig', { defaultValue: 'Fig.' })} 2`}
        title={t('chars.mc.rheo', { defaultValue: 'Rheobase' })}
      >
        <p className="ai-big">
          {Math.round(rheo)} <span>pA</span>
        </p>
        <p className="ai-fig-note">
          {x < rheo
            ? t('chars.mc.below', { defaultValue: 'The chosen current is below it: the soma never reaches threshold.' })
            : t('chars.mc.above', { defaultValue: 'The chosen current is above it: the soma fires.' })}
        </p>
      </Fig>
    </>
  );
}

function Rate({ x, time }: Omit<P, 'volt'>) {
  const { t } = useTranslation('c-rmhtech');
  const fps = useMemo(() => rateFixedPoints(x), [x]);
  const low = useMemo(() => rateTrace(x, 0, 100), [x]);
  const high = useMemo(() => rateTrace(x, 100, 100), [x]);
  const rs = useMemo(() => range(0, 100, 100), []);
  const curve = useMemo(() => rs.map((r) => ratePhi(RATE_DEFAULTS.w * r + x)), [rs, x]);
  return (
    <>
      <Fig
        n={`${t('chars.fig', { defaultValue: 'Fig.' })} 1`}
        title={t('chars.rate.fp', { defaultValue: 'Transfer curve and fixed points' })}
        note={`${fps.length} ${t('chars.rate.n', { defaultValue: 'fixed points' })}`}
      >
        <Plot
          xDomain={[0, 100]}
          yDomain={[0, 100]}
          xTicks={[0, 25, 50, 75, 100]}
          yTicks={[0, 25, 50, 75, 100]}
          xLabel={t('chars.rate.r', { defaultValue: 'r (Hz)' })}
          yLabel="φ(wr + h) (Hz)"
          series={[
            { x: rs, y: rs, stroke: 'var(--plot-b)', dash: '5 3' },
            { x: rs, y: curve },
          ]}
          marks={fps.map((p) => ({ x: p.r, y: p.r, hollow: !p.stable }))}
          label={t('chars.rate.fp.alt', {
            defaultValue:
              'The sigmoid transfer curve against the identity line. Where they cross are the fixed points: filled dots are stable, hollow dots unstable.',
          })}
        />
        <p className="ai-key">
          <i className="is-dot" /> {t('chars.stable', { defaultValue: 'stable' })} <i className="is-dot is-hollow" />{' '}
          {t('chars.unstable', { defaultValue: 'unstable' })}
        </p>
      </Fig>
      <Fig
        n={`${t('chars.fig', { defaultValue: 'Fig.' })} 2`}
        title={t('chars.rate.t', { defaultValue: 'Rate over time from two starting points' })}
      >
        <Plot
          xDomain={[0, 100]}
          yDomain={[0, 100]}
          xTicks={[0, 20, 40, 60, 80, 100]}
          yTicks={[0, 50, 100]}
          xLabel={time}
          yLabel={t('chars.rate.r', { defaultValue: 'r (Hz)' })}
          series={[
            { x: low.t, y: low.r },
            { x: high.t, y: high.r, stroke: 'var(--plot-b)', dash: '5 3' },
          ]}
          label={t('chars.rate.t.alt', {
            defaultValue:
              'Population rate over time from a silent start and from a fully active start. With two stable fixed points the two runs settle at different rates.',
          })}
        />
      </Fig>
    </>
  );
}
