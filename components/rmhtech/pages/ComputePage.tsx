/**
 * The compute-budget calculator: neurons x synapses x rate x dt in, memory,
 * synaptic events per second, FLOP per second and communication out, with the
 * formula in MathML and every constant editable. Server HTML renders the default
 * (Potjans-Diesmann scale) so the page is complete before scripts run.
 */
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Flythrough, FlythroughSection } from '@/components/venture-fx';
import { useRungText } from '../rungs';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Frame, Gear } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';
import { Eq, Mi, Mn, Mo, Sub } from '../Math';
import { COMPUTE_DEFAULTS, RUNGS, estimateCompute, formatSi, rungEstimate } from '@/lib/adaptive-intelligence/compute';
import type { ComputeInput } from '@/lib/adaptive-intelligence/compute';

type Key = keyof ComputeInput;

function NumberField({
  k,
  label,
  value,
  onChange,
  step,
}: {
  k: Key;
  label: string;
  value: number;
  onChange: (k: Key, v: number) => void;
  step?: string;
}) {
  const id = useId();
  return (
    <label className="k-field" htmlFor={id}>
      <span className="k-field-label">{label}</span>
      <input
        id={id}
        name={k}
        type="number"
        inputMode="decimal"
        min={0}
        step={step ?? 'any'}
        value={Number.isFinite(value) ? value : ''}
        onChange={(e) => onChange(k, e.target.value === '' ? NaN : Number(e.target.value))}
      />
    </label>
  );
}

function LadderFlight() {
  const { t } = useTranslation('c-rmhtech');
  const text = useRungText();
  const lf = useLocaleFormat();
  return (
    <section className="k-sec k-fx-fly-sec" aria-labelledby="fly-h">
      <div className="k-wrap">
        <PlateHead
          id="fly-h"
          plate="III"
          family="Scala"
          title={t('compute.fly.title', { defaultValue: 'The ladder, rung by rung' })}
          lede={t('compute.fly.lede', {
            defaultValue:
              'The same seven rungs as the home page, with the formula’s defaults. Fly through them, or read them as a list.',
          })}
        />
      </div>
      <Flythrough
        enterLabel={t('compute.fly.on', { defaultValue: 'Fly up the ladder' })}
        exitLabel={t('compute.fly.off', { defaultValue: 'Back to the page' })}
        navLabel={t('compute.fly.nav', { defaultValue: 'Rungs' })}
        toggleClassName="k-fx-toggle"
        className="k-fx-fly"
      >
        {RUNGS.map((r) => {
          const e = rungEstimate(r);
          return (
            <FlythroughSection key={r.id} label={text[r.id].name} className="k-fx-rung">
              <h3 className="k-heading">{text[r.id].name}</h3>
              <p className="k-body">{text[r.id].today}</p>
              <p className="k-small">
                {r.approximate ? '≈ ' : ''}
                {lf.number(r.neurons)} {t('compute.fly.neurons', { defaultValue: 'neurons' })} · {formatSi(e.memoryBytes, 'B')} ·{' '}
                {formatSi(e.flopPerSecond, 'FLOP/s')}
              </p>
            </FlythroughSection>
          );
        })}
      </Flythrough>
    </section>
  );
}

export default function ComputePage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  const pd = RUNGS.find((r) => r.id === 'microcircuit')!;
  const [v, setV] = useState<ComputeInput>({
    ...COMPUTE_DEFAULTS,
    neurons: pd.neurons,
    synapsesPerNeuron: pd.synapsesPerNeuron,
    rateHz: pd.rateHz,
    ranks: 64,
  });
  const set = (k: Key, n: number) => setV((cur) => ({ ...cur, [k]: n }));
  const valid = Object.values(v).every((x) => Number.isFinite(x) && x >= 0) && v.dtMs > 0;
  const e = valid ? estimateCompute(v) : null;
  const out = (label: string, value: string, id: string) => (
    <div key={id}>
      <dt>{label}</dt>
      <dd>{value}</dd>
    </div>
  );
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="IV"
        family="Computatio"
        title={t('compute.hero.title', { defaultValue: 'Compute budget' })}
        line={t('compute.hero.line', {
          defaultValue:
            'Neurons, synapses, rate and time step in; memory, synaptic events, FLOP and communication out. The formula is on the page and every constant is yours to change.',
        })}
        specimen={<Gear teeth={32} spokes={8} className="k-phero-svg" />}
      />
      <section className="k-sec" aria-labelledby="calc-h">
        <div className="k-wrap k-contact">
          <Frame className="k-form-frame">
            <h2 className="k-heading" id="calc-h">
              {t('compute.in.title', { defaultValue: 'Network and constants' })}
            </h2>
            <div className="k-form">
              <NumberField
                k="neurons"
                label={t('compute.f.neurons', { defaultValue: 'Neurons, N' })}
                value={v.neurons}
                onChange={set}
              />
              <NumberField
                k="synapsesPerNeuron"
                label={t('compute.f.k', { defaultValue: 'Synapses per neuron, K' })}
                value={v.synapsesPerNeuron}
                onChange={set}
              />
              <NumberField
                k="rateHz"
                label={t('compute.f.rate', { defaultValue: 'Mean firing rate, r (Hz)' })}
                value={v.rateHz}
                onChange={set}
              />
              <NumberField
                k="dtMs"
                label={t('compute.f.dt', { defaultValue: 'Time step, dt (ms)' })}
                value={v.dtMs}
                onChange={set}
              />
              <NumberField
                k="flopPerUpdate"
                label={t('compute.f.fn', { defaultValue: 'FLOP per neuron update' })}
                value={v.flopPerUpdate}
                onChange={set}
              />
              <NumberField
                k="flopPerEvent"
                label={t('compute.f.fs', { defaultValue: 'FLOP per synaptic event' })}
                value={v.flopPerEvent}
                onChange={set}
              />
              <NumberField
                k="bytesPerSynapse"
                label={t('compute.f.bs', { defaultValue: 'Bytes per synapse' })}
                value={v.bytesPerSynapse}
                onChange={set}
              />
              <NumberField
                k="bytesPerNeuron"
                label={t('compute.f.bn', { defaultValue: 'Bytes per neuron' })}
                value={v.bytesPerNeuron}
                onChange={set}
              />
              <NumberField
                k="bytesPerSpike"
                label={t('compute.f.bm', { defaultValue: 'Bytes per spike message' })}
                value={v.bytesPerSpike}
                onChange={set}
              />
              <NumberField
                k="ranks"
                label={t('compute.f.ranks', { defaultValue: 'Compute ranks' })}
                value={v.ranks}
                onChange={set}
              />
              <p className="k-small">
                {t('compute.note', {
                  defaultValue:
                    'Starts at the Potjans–Diesmann microcircuit: 77,169 neurons, 3,900 synapses each, 3 Hz, 64 ranks.',
                })}
              </p>
            </div>
          </Frame>
          <div className="k-direct">
            <PlateHead
              id="out-h"
              plate="I"
              family="Summa"
              title={t('compute.out.title', { defaultValue: 'Per second of biological time, in real time' })}
            />
            {e ? (
              <dl className="k-facts" aria-live="polite">
                {out(t('compute.o.synapses', { defaultValue: 'Synapses' }), formatSi(e.synapses, ''), 's')}
                {out(t('compute.o.memory', { defaultValue: 'Memory' }), formatSi(e.memoryBytes, 'B'), 'm')}
                {out(
                  t('compute.o.updates', { defaultValue: 'Neuron updates' }),
                  formatSi(e.updatesPerSecond, '/s'),
                  'u',
                )}
                {out(
                  t('compute.o.events', { defaultValue: 'Synaptic events' }),
                  formatSi(e.eventsPerSecond, '/s'),
                  'e',
                )}
                {out(t('compute.o.flops', { defaultValue: 'Compute' }), formatSi(e.flopPerSecond, 'FLOP/s'), 'f')}
                {out(t('compute.o.spikes', { defaultValue: 'Spikes' }), formatSi(e.spikesPerSecond, '/s'), 'k')}
                {out(
                  t('compute.o.comm', { defaultValue: 'Spike communication' }),
                  formatSi(e.commBytesPerSecond, 'B/s'),
                  'c',
                )}
              </dl>
            ) : (
              <p className="k-body" role="status">
                {t('compute.invalid', { defaultValue: 'Enter non-negative numbers, and a time step above zero.' })}
              </p>
            )}
          </div>
        </div>
      </section>
      <Divider />
      <section className="k-sec" aria-labelledby="formula-h">
        <div className="k-wrap k-reading">
          <PlateHead
            id="formula-h"
            plate="II"
            family="Aequatio"
            title={t('compute.formula.title', { defaultValue: 'The formula' })}
            lede={t('compute.formula.lede', {
              defaultValue:
                'A first-order count for a clock-driven point-neuron network. Cost has two parts: advancing every neuron every step, and delivering every synaptic event.',
            })}
          />
          <div className="k-eqs" data-rise="">
            <Eq label={t('compute.eq.flops', { defaultValue: 'Compute per second' })}>
              <Sub b="F" s="s" />
              <Mo c="=" />
              <mi>N</mi>
              <mfrac>
                <Mn c="1000" />
                <mrow>
                  <mi>d</mi>
                  <mi>t</mi>
                </mrow>
              </mfrac>
              <Sub b="f" s="n" />
              <Mo c="+" />
              <mi>N</mi>
              <mi>K</mi>
              <mi>r</mi>
              <Sub b="f" s="s" />
            </Eq>
            <Eq label={t('compute.eq.memory', { defaultValue: 'Memory' })}>
              <Mi c="M" />
              <Mo c="=" />
              <mi>N</mi>
              <mi>K</mi>
              <Sub b="b" s="s" />
              <Mo c="+" />
              <mi>N</mi>
              <Sub b="b" s="n" />
            </Eq>
            <Eq label={t('compute.eq.comm', { defaultValue: 'Spike communication' })}>
              <Sub b="B" s="c" />
              <Mo c="=" />
              <mi>N</mi>
              <mi>r</mi>
              <Sub b="b" s="m" />
              <mi>min</mi>
              <mo>(</mo>
              <mtext>ranks</mtext>
              <mo>,</mo>
              <mi>K</mi>
              <mo>)</mo>
            </Eq>
          </div>
          <ul className="k-list" data-stagger="">
            <li>
              {t('compute.why.1', {
                defaultValue:
                  'It assumes every spike is sent to as many ranks as it has targets, capped at the number of ranks. Real simulators compress this; the number is an upper bound.',
              })}
            </li>
            <li>
              {t('compute.why.2', {
                defaultValue:
                  'It counts arithmetic, not time. Spiking networks are bound by memory bandwidth and communication latency far more than by FLOP, so the real cost of a run is higher than the FLOP figure suggests.',
              })}
            </li>
            <li>
              {t('compute.why.3', {
                defaultValue:
                  'It prices a point-neuron model. A multi-compartment model multiplies the per-neuron cost by its number of compartments.',
              })}
            </li>
          </ul>
        </div>
      </section>
      <LadderFlight />
      <ClosingBand line={t('compute.close.line', { defaultValue: 'Price the run before you run it.' })}>
        <Cta to="/adaptive-intelligence/neuromorphic">
          {t('compute.close.nm', { defaultValue: 'What a chip changes' })}
        </Cta>
        <Cta to="/adaptive-intelligence/emulator" variant="line">
          {t('compute.close.emu', { defaultValue: 'See the Emulator size a run' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
