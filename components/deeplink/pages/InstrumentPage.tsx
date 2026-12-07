/**
 * The instrument: five working calculators over the formulas the site cites (information transfer rate, sampling and
 * aliasing, thermal noise, chance levels for a finite test set) and a decoder explorer that refits the simulated
 * Kalman decoder as the population changes. Every number is computed in the page from components/deeplink/math; the
 * server renders the defaults, so the page reads complete before any script runs.
 */
import { MomentumField } from '@/components/venture-fx';
import { useDeferredValue, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ItrFigure, KalmanFigure } from '../figures/figures';
import { bitsPerMinute, chanceAccuracy, wolpawBits } from '../math/itr';
import { aliasFrequency, satisfiesNyquist, thermalNoiseVrms } from '../math/signal';
import { chanceThreshold } from '../math/stats';
import { AliasFold, ChanceThreshold, ItrRate, MathBlock, Nyquist, ThermalNoise, WolpawItr } from '../MathBlock';
import { usePageMotion } from '../motion/usePageMotion';
import { PlateFrame } from '../ornament';
import { Cite, NextPlates, PageHero, SectionHead } from '../shared';

/** A labelled slider with its value beside it. */
function Dial({
  label,
  value,
  min,
  max,
  step,
  unit,
  onChange,
  format = (v) => String(v),
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  unit?: string;
  onChange: (v: number) => void;
  format?: (v: number) => string;
}) {
  const id = useId();
  return (
    <div className="dl-dial">
      <label htmlFor={id} className="dl-dial-label">
        {label}
      </label>
      <input
        id={id}
        className="dl-dial-input"
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.currentTarget.value))}
      />
      <output htmlFor={id} className="dl-dial-value">
        {format(value)}
        {unit ? <span className="dl-dial-unit"> {unit}</span> : null}
      </output>
    </div>
  );
}

function Readout({ items }: { items: { label: string; value: string; note?: string }[] }) {
  return (
    <dl className="dl-readout" aria-live="polite">
      {items.map((it) => (
        <div key={it.label}>
          <dt>{it.label}</dt>
          <dd>
            {it.value}
            {it.note ? <span className="dl-readout-note">{it.note}</span> : null}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function ItrCalculator() {
  const { t } = useTranslation('c-deeplink');
  const [n, setN] = useState(4);
  const [p, setP] = useState(0.85);
  const [secs, setSecs] = useState(3);
  const bits = wolpawBits(n, p);
  const atChance = p <= chanceAccuracy(n);
  return (
    <PlateFrame as="section" className="dl-calc dl-rise" labelledBy="dl-calc-itr">
      <h3 id="dl-calc-itr" className="dl-calc-title">
        {t('inst.itr.title', { defaultValue: 'Information transfer rate' })}
      </h3>
      <MathBlock label={t('inst.itr.eq', { defaultValue: 'Wolpaw bits per selection' })}>
        <WolpawItr />
      </MathBlock>
      <MathBlock label={t('inst.itr.eq-rate', { defaultValue: 'Bits per minute' })}>
        <ItrRate />
      </MathBlock>
      <div className="dl-dials">
        <Dial label={t('inst.itr.n', { defaultValue: 'Targets, N' })} value={n} min={2} max={64} step={1} onChange={setN} />
        <Dial
          label={t('inst.itr.p', { defaultValue: 'Accuracy, P' })}
          value={p}
          min={0}
          max={1}
          step={0.01}
          onChange={setP}
          format={(v) => `${Math.round(v * 100)}%`}
        />
        <Dial
          label={t('inst.itr.t', { defaultValue: 'Time per selection, T' })}
          value={secs}
          min={0.5}
          max={20}
          step={0.5}
          unit="s"
          onChange={setSecs}
        />
      </div>
      <Readout
        items={[
          { label: t('inst.itr.bits', { defaultValue: 'Bits per selection' }), value: bits.toFixed(3) },
          { label: t('inst.itr.bpm', { defaultValue: 'Bits per minute' }), value: bitsPerMinute(n, p, secs).toFixed(1) },
          {
            label: t('inst.itr.chance', { defaultValue: 'Chance accuracy' }),
            value: `${(chanceAccuracy(n) * 100).toFixed(1)}%`,
            note: atChance ? t('inst.itr.at-chance', { defaultValue: ' At or below chance: no information.' }) : undefined,
          },
        ]}
      />
      <p className="dl-calc-note">
        {t('inst.itr.assume', {
          defaultValue:
            'The formula assumes equally likely targets, errors spread evenly over the wrong targets, and no time spent correcting them. Real interfaces break all three, which is why the co-scientist reports the assumptions with the number (Wolpaw et al. 2002; Yuan et al. 2013).',
        })}{' '}
        <Cite id="wolpaw2002" /> · <Cite id="yuan2013" />
      </p>
    </PlateFrame>
  );
}

function SamplingCalculator() {
  const { t } = useTranslation('c-deeplink');
  const [fs, setFs] = useState(30);
  const [f, setF] = useState(7);
  const ok = satisfiesNyquist(fs, f);
  return (
    <PlateFrame as="section" className="dl-calc dl-rise" labelledBy="dl-calc-nyq">
      <h3 id="dl-calc-nyq" className="dl-calc-title">
        {t('inst.nyq.title', { defaultValue: 'Sampling and aliasing' })}
      </h3>
      <MathBlock label={t('inst.nyq.eq', { defaultValue: 'Nyquist condition' })}>
        <Nyquist />
      </MathBlock>
      <MathBlock label={t('inst.nyq.eq-alias', { defaultValue: 'Alias frequency' })}>
        <AliasFold />
      </MathBlock>
      <div className="dl-dials">
        <Dial label={t('inst.nyq.fs', { defaultValue: 'Sampling rate, fₛ' })} value={fs} min={1} max={40} step={0.5} unit="kHz" onChange={setFs} />
        <Dial label={t('inst.nyq.f', { defaultValue: 'Highest frequency, f' })} value={f} min={0.1} max={20} step={0.1} unit="kHz" onChange={setF} />
      </div>
      <Readout
        items={[
          {
            label: t('inst.nyq.ok', { defaultValue: 'Nyquist satisfied' }),
            value: ok ? t('inst.yes', { defaultValue: 'Yes' }) : t('inst.no', { defaultValue: 'No' }),
          },
          { label: t('inst.nyq.alias', { defaultValue: 'Appears at' }), value: `${aliasFrequency(f, fs).toFixed(2)} kHz` },
        ]}
      />
      <p className="dl-calc-note">
        {t('inst.nyq.note', {
          defaultValue:
            'Extracellular spike waveforms carry energy up to several kilohertz, so spike-band recordings are commonly sampled near 30 kHz. An anti-aliasing filter must remove what lies above half the sampling rate before sampling; afterwards it cannot be told apart from real signal (Shannon 1949).',
        })}{' '}
        <Cite id="shannon1949" />
      </p>
    </PlateFrame>
  );
}

function NoiseCalculator() {
  const { t } = useTranslation('c-deeplink');
  const [r, setR] = useState(100);
  const [temp, setTemp] = useState(310);
  const [bw, setBw] = useState(10);
  const v = thermalNoiseVrms(r * 1e3, temp, bw * 1e3) * 1e6;
  return (
    <PlateFrame as="section" className="dl-calc dl-rise" labelledBy="dl-calc-noise">
      <h3 id="dl-calc-noise" className="dl-calc-title">
        {t('inst.noise.title', { defaultValue: 'Thermal noise floor' })}
      </h3>
      <MathBlock label={t('inst.noise.eq', { defaultValue: 'Johnson–Nyquist noise' })}>
        <ThermalNoise />
      </MathBlock>
      <div className="dl-dials">
        <Dial label={t('inst.noise.r', { defaultValue: 'Resistance, R' })} value={r} min={1} max={2000} step={1} unit="kΩ" onChange={setR} />
        <Dial label={t('inst.noise.temp', { defaultValue: 'Temperature, T' })} value={temp} min={270} max={320} step={1} unit="K" onChange={setTemp} />
        <Dial label={t('inst.noise.bw', { defaultValue: 'Bandwidth, Δf' })} value={bw} min={0.1} max={20} step={0.1} unit="kHz" onChange={setBw} />
      </div>
      <Readout items={[{ label: t('inst.noise.v', { defaultValue: 'RMS noise voltage' }), value: `${v.toFixed(2)} µV` }]} />
      <p className="dl-calc-note">
        {t('inst.noise.note', {
          defaultValue:
            'This is the floor set by the real part of the electrode impedance alone. Amplifier noise, biological background activity and interference add to it, so measured noise is higher.',
        })}
      </p>
    </PlateFrame>
  );
}

function ChanceCalculator() {
  const { t } = useTranslation('c-deeplink');
  const [n, setN] = useState(60);
  const [k, setK] = useState(2);
  const thr = chanceThreshold(n, k);
  return (
    <PlateFrame as="section" className="dl-calc dl-rise" labelledBy="dl-calc-chance">
      <h3 id="dl-calc-chance" className="dl-calc-title">
        {t('inst.chance.title', { defaultValue: 'Chance level for a finite test set' })}
      </h3>
      <MathBlock label={t('inst.chance.eq', { defaultValue: 'Binomial chance threshold' })}>
        <ChanceThreshold />
      </MathBlock>
      <div className="dl-dials">
        <Dial label={t('inst.chance.n', { defaultValue: 'Test trials, n' })} value={n} min={10} max={1000} step={10} onChange={setN} />
        <Dial label={t('inst.chance.k', { defaultValue: 'Classes' })} value={k} min={2} max={10} step={1} onChange={setK} />
      </div>
      <Readout
        items={[
          { label: t('inst.chance.naive', { defaultValue: 'Naive chance' }), value: `${(100 / k).toFixed(1)}%` },
          { label: t('inst.chance.thr', { defaultValue: 'Accuracy needed (p < 0.05)' }), value: `${(thr * 100).toFixed(1)}%` },
        ]}
      />
      <p className="dl-calc-note">
        {t('inst.chance.note', {
          defaultValue:
            'With few trials, a classifier can beat 1/classes by luck. The threshold is the smallest accuracy whose one-sided binomial tail probability under chance is below 5% (Combrisson & Jerbi 2015). It assumes independent trials and balanced classes.',
        })}{' '}
        <Cite id="combrisson2015" />
      </p>
    </PlateFrame>
  );
}

function DecoderExplorer() {
  const { t } = useTranslation('c-deeplink');
  const [units, setUnits] = useState(32);
  const deferred = useDeferredValue(units);
  return (
    <section className="dl-explorer dl-rise" aria-labelledby="dl-explorer-title">
      <h3 id="dl-explorer-title" className="dl-calc-title">
        {t('inst.explorer.title', { defaultValue: 'Decoder explorer' })}
      </h3>
      <p>
        {t('inst.explorer.lede', {
          defaultValue:
            'Change the number of recorded units and the Kalman decoder is refitted on a new simulated population. Fewer units, noisier decoding; the R² in the caption is computed on held-out data each time.',
        })}
      </p>
      <div className="dl-dials">
        <Dial label={t('inst.explorer.units', { defaultValue: 'Recorded units' })} value={units} min={4} max={96} step={4} onChange={setUnits} />
      </div>
      <KalmanFigure n="IV.2" units={deferred} />
    </section>
  );
}

export function InstrumentPage() {
  const { t } = useTranslation('c-deeplink');
  const scope = usePageMotion<HTMLDivElement>();
  return (
    <div ref={scope} className="dl-page dl-instrument">
      <PageHero
        plate={t('inst.plate', { defaultValue: 'Plate V' })}
        label={t('inst.label', { defaultValue: 'Brass, glass and arithmetic' })}
        title={t('inst.title', { defaultValue: 'The instrument' })}
        lede={t('inst.lede', {
          defaultValue:
            'The calculations the co-scientist runs most often, laid out to be turned by hand. Each states its formula and its assumptions; none of them is a measurement.',
        })}
      />
      <section className="dl-section dl-wrap" aria-labelledby="dl-inst-calcs">
        <SectionHead
          id="dl-inst-calcs"
          label={t('inst.calcs-label', { defaultValue: 'Four dials' })}
          title={t('inst.calcs-title', { defaultValue: 'Rates, rates of sampling, noise and luck' })}
        />
        <div className="dl-calc-grid">
          <ItrCalculator />
          <SamplingCalculator />
          <NoiseCalculator />
          <ChanceCalculator />
        </div>
      </section>
      <section className="dl-section dl-wrap" aria-labelledby="dl-inst-figs">
        <SectionHead
          id="dl-inst-figs"
          label={t('inst.figs-label', { defaultValue: 'Curves' })}
          title={t('inst.figs-title', { defaultValue: 'What the dials trace out' })}
        />
        <div className="dl-split">
          <ItrFigure n="IV.1" />
          <DecoderExplorer />
        </div>
      </section>
      <section className="dl-section dl-wrap" aria-labelledby="dl-inst-cabinet">
        <SectionHead
          id="dl-inst-cabinet"
          label={t('inst.cabinet-label', { defaultValue: 'The cabinet of decoders' })}
          title={t('inst.cabinet-title', { defaultValue: 'Pick one up' })}
        />
        <p className="dl-lede dl-rise">
          {t('inst.cabinet-lede', {
            defaultValue: 'Six model families the co-scientist compares, as brass curiosities. Throw them, stack them; the order they land in means nothing, which is the point: rankings come from held-out data, not from a shelf.',
          })}
        </p>
        <MomentumField
          label={t('inst.cabinet-label-a11y', { defaultValue: 'Decoder families as throwable objects' })}
          className="dl-momentum"
          gravity={0.4}
          bodies={[
            { shape: 'icosahedron', color: '#d9b65c', metalness: 1, roughness: 0.3, label: t('inst.m1', { defaultValue: 'Linear (ridge)' }) },
            { shape: 'torus', color: '#d9b65c', metalness: 1, roughness: 0.25, label: t('inst.m2', { defaultValue: 'Kalman filter' }) },
            { shape: 'octahedron', color: '#b3263a', metalness: 0.4, roughness: 0.2, label: t('inst.m3', { defaultValue: 'ReFIT-style' }) },
            { shape: 'dodecahedron', color: '#2c4fb8', metalness: 0.5, roughness: 0.2, label: t('inst.m4', { defaultValue: 'Recurrent network' }) },
            { shape: 'torusKnot', color: '#f1e6c8', metalness: 0.6, roughness: 0.3, label: t('inst.m5', { defaultValue: 'Latent dynamics' }) },
            { shape: 'sphere', color: '#8f6d27', metalness: 1, roughness: 0.35, label: t('inst.m6', { defaultValue: 'Chance baseline' }) },
          ]}
        />
      </section>
      <NextPlates
        links={[
          {
            to: '/deeplink/methods',
            label: t('inst.next-methods', { defaultValue: 'Methods' }),
            line: t('inst.next-methods-line', { defaultValue: 'Where these numbers fit in an evaluation.' }),
          },
          {
            to: '/deeplink/capabilities/closed-loop-simulation',
            label: t('inst.next-cl', { defaultValue: 'Closed-loop simulation' }),
            line: t('inst.next-cl-line', { defaultValue: 'Why offline rates overstate online ones.' }),
          },
        ]}
      />
    </div>
  );
}
