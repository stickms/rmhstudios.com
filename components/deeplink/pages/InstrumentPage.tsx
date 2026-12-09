/**
 * The instrument: an astronomer's instrument. A black enamel screen in a gilt graduated bezel, the calculators as
 * lapis panels beside it. Four calculators and a decoder explorer are its modules; the one you touch is on the screen,
 * a trace over a graticule with a waterfall under it that keeps the last forty settings as rows (newest on top). Every number is computed in the page from components/deeplink/math; the
 * server renders the defaults and the readouts, so the page reads complete before any script runs.
 */
import type { ReactNode } from 'react';
import { useDeferredValue, useEffect, useId, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ItrFigure, KalmanFigure } from '../figures/figures';
import { bitsPerMinute, chanceAccuracy, wolpawBits } from '../math/itr';
import { buildScene } from '../math/scene';
import type { ModuleId, Params, Scene } from '../math/scene';
import { aliasFrequency, quantisationSnrDb, satisfiesNyquist, thermalNoiseVrms } from '../math/signal';
import { chanceThreshold } from '../math/stats';
import { AliasFold, ChanceThreshold, ChanceThresholdNarrow, ItrRate, MathBlock, Nyquist, QuantisationSnr, ThermalNoise, WolpawItr, WolpawItrNarrow } from '../MathBlock';
import { DlLink, Sources } from '../shared';
import { TitleBand } from '../pieces';

const HISTORY = 40;

/**
 * The mater's limb, drawn once: 360 ticks (every fifth longer, every tenth longer again, a numeral every thirty degrees),
 * scale read inward from the rim, in a viewBox of 600 units. Proportions follow the Regiomontanus astrolabe (Met 923639): a
 * graduated ring round a plain field. Flat gilt, no picture.
 */
const LIMB = (() => {
  let minor = '';
  let major = '';
  const R = 296;
  for (let deg = 0; deg < 360; deg++) {
    const a = (deg * Math.PI) / 180;
    const len = deg % 30 === 0 ? 24 : deg % 10 === 0 ? 17 : deg % 5 === 0 ? 12 : 6;
    const x0 = Math.sin(a) * R;
    const y0 = -Math.cos(a) * R;
    const x1 = Math.sin(a) * (R - len);
    const y1 = -Math.cos(a) * (R - len);
    const seg = `M${x0.toFixed(1)} ${y0.toFixed(1)}L${x1.toFixed(1)} ${y1.toFixed(1)}`;
    if (deg % 5 === 0) major += seg;
    else minor += seg;
  }
  const numerals = Array.from({ length: 12 }, (_, i) => {
    const deg = i * 30;
    const a = (deg * Math.PI) / 180;
    return { deg, x: Math.sin(a) * 262, y: -Math.cos(a) * 262 };
  });
  return { minor, major, numerals };
})();

function Limb() {
  return (
    <svg className="in-limb" viewBox="-300 -300 600 600" aria-hidden="true" focusable="false">
      <circle className="in-limb-rim" r="298" />
      <circle className="in-limb-inner" r="246" />
      <path className="in-limb-minor" d={LIMB.minor} />
      <path className="in-limb-major" d={LIMB.major} />
      {LIMB.numerals.map((n) => (
        <text key={n.deg} className="in-limb-num" x={n.x} y={n.y} textAnchor="middle" dominantBaseline="central">
          {n.deg}
        </text>
      ))}
    </svg>
  );
}

/* ── the screen ──────────────────────────────────────────────────────────── */

const css = (el: Element, name: string) => getComputedStyle(el).getPropertyValue(name).trim();

/** Paints the graticule and traces. Clamped to a device pixel ratio of 2; one paint per change, no loop. */
function paintScope(c: HTMLCanvasElement, scene: Scene) {
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = c.clientWidth;
  const h = c.clientHeight;
  if (!w || !h) return;
  if (c.width !== Math.round(w * dpr)) {
    c.width = Math.round(w * dpr);
    c.height = Math.round(h * dpr);
  }
  const g = c.getContext('2d');
  if (!g) return;
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  const ink = css(c, '--pg-ink');
  const mute = css(c, '--pg-mute');
  const trace = css(c, '--in-trace');
  const second = css(c, '--in-trace-2');
  const grid = css(c, '--in-grid');
  g.clearRect(0, 0, w, h);
  const ml = 12;
  const mr = 12;
  const mt = 16;
  const mb = 26;
  const pw = w - ml - mr;
  const ph = h - mt - mb;
  // Gilt-lo hairlines only at the 25% stops, and a graduated edge (a tick every 5%, longer every 25%): the limb's graduation, not chart paper.
  g.lineWidth = 1;
  g.strokeStyle = grid;
  for (const f of [0.25, 0.5, 0.75]) {
    const x = Math.round(ml + pw * f) + 0.5;
    const y = Math.round(mt + ph * f) + 0.5;
    g.beginPath();
    g.moveTo(x, mt);
    g.lineTo(x, mt + ph);
    g.moveTo(ml, y);
    g.lineTo(ml + pw, y);
    g.stroke();
  }
  for (let i = 0; i <= 20; i++) {
    const len = i % 5 === 0 ? 8 : 4;
    const x = Math.round(ml + (pw * i) / 20) + 0.5;
    const y = Math.round(mt + (ph * i) / 20) + 0.5;
    g.beginPath();
    g.moveTo(x, mt + ph);
    g.lineTo(x, mt + ph - len);
    g.moveTo(ml, y);
    g.lineTo(ml + len, y);
    g.stroke();
  }
  g.strokeStyle = mute;
  g.strokeRect(ml + 0.5, mt + 0.5, pw, ph);
  const line = (ys: Float32Array, colour: string, width: number, dash: number[]) => {
    g.beginPath();
    g.setLineDash(dash);
    g.strokeStyle = colour;
    g.lineWidth = width;
    g.lineJoin = 'round';
    for (let i = 0; i < ys.length; i++) {
      const x = ml + (i / (ys.length - 1)) * pw;
      const y = mt + ph - ys[i]! * ph;
      if (i) g.lineTo(x, y);
      else g.moveTo(x, y);
    }
    g.stroke();
    g.setLineDash([]);
  };
  if (scene.ref) line(scene.ref, second, 1.5, [6, 4]);
  line(scene.main, trace, 2, []);
  g.font = '12px "JetBrains Mono", ui-monospace, monospace';
  g.textBaseline = 'alphabetic';
  g.fillStyle = ink;
  for (const t of scene.xTicks) {
    g.textAlign = t.at < 0.04 ? 'left' : t.at > 0.96 ? 'right' : 'center';
    g.fillText(t.label, ml + t.at * pw, h - 8);
  }
  g.strokeStyle = mute;
  g.setLineDash([3, 3]);
  scene.cursors.forEach((cur, i) => {
    const x = Math.round(ml + cur.at * pw) + 0.5;
    g.beginPath();
    g.moveTo(x, mt);
    g.lineTo(x, mt + ph);
    g.stroke();
    g.setLineDash([]);
    g.textAlign = cur.at > 0.7 ? 'right' : 'left';
    g.fillText(cur.label, x + (cur.at > 0.7 ? -5 : 5), mt + 13 + i * 15);
    g.setLineDash([3, 3]);
  });
  g.setLineDash([]);
}

/** Dark to green to pale: one row per past setting, newest on top. */
function paintWaterfall(c: HTMLCanvasElement, rows: Float32Array[]) {
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = c.clientWidth;
  const h = c.clientHeight;
  if (!w || !h) return;
  if (c.width !== Math.round(w * dpr)) {
    c.width = Math.round(w * dpr);
    c.height = Math.round(h * dpr);
  }
  const g = c.getContext('2d');
  if (!g) return;
  g.setTransform(1, 0, 0, 1, 0, 0);
  const bg = css(c, '--in-screen');
  g.fillStyle = bg;
  g.fillRect(0, 0, c.width, c.height);
  const rh = c.height / HISTORY;
  const lo = [8, 16, 31];
  const hi = [170, 240, 230];
  rows.forEach((row, r) => {
    const age = 1 - r / HISTORY;
    const cw = c.width / row.length;
    for (let i = 0; i < row.length; i++) {
      const v = Math.pow(row[i]!, 0.8) * (0.45 + 0.55 * age);
      g.fillStyle = `rgb(${lo.map((l, k) => Math.round(l + (hi[k]! - l) * v)).join(',')})`;
      g.fillRect(i * cw, r * rh, Math.ceil(cw) + 0.5, Math.ceil(rh));
    }
  });
}

function Screen({ scene, rows, label, value, unit }: { scene: Scene; rows: Float32Array[]; label: string; value: string; unit: string }) {
  const { t } = useTranslation('c-deeplink');
  const a = useRef<HTMLCanvasElement>(null);
  const b = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const ca = a.current;
    const cb = b.current;
    if (!ca || !cb) return;
    const draw = () => {
      paintScope(ca, scene);
      paintWaterfall(cb, rows);
    };
    draw();
    const ro = new ResizeObserver(draw);
    ro.observe(ca);
    return () => ro.disconnect();
  }, [scene, rows]);
  return (
    <figure className="in-screen" data-dl-ornament="astrolabe-mater">
      <figcaption className="in-screen-head">
        <span className="in-mode">{label}</span>
        <span className="in-big" aria-live="polite" aria-atomic="true">
          <bdi dir="ltr">
            {value}
            <span className="in-big-unit"> {unit}</span>
          </bdi>
        </span>
      </figcaption>
      <div className="in-ring">
        <Limb />
        <span className="in-bezel in-bezel-v dl-sc" aria-hidden="true">
          {t('inst.bezel-v', { defaultValue: 'V/div' })}
        </span>
        <span className="in-bezel in-bezel-t dl-sc" aria-hidden="true">
          {t('inst.bezel-t', { defaultValue: 'ms/div' })}
        </span>
        <div className="in-glass">
          <canvas ref={a} className="in-scope" aria-hidden="true" />
          <canvas ref={b} className="in-waterfall" aria-hidden="true" />
        </div>
      </div>
      <p className="in-bezel-engraving dl-sc" aria-hidden="true">
        {t('inst.bezel', { defaultValue: 'RMH Deeplink, 0 to 20 kHz' })}
      </p>
      <p className="in-axes">
        {t('inst.axes', { defaultValue: 'x: {{x}} · y: {{y}} · below: the last {{n}} settings, newest on top, opening with a run-in of P', x: scene.xUnit, y: scene.yUnit, n: HISTORY })}
      </p>
    </figure>
  );
}

/* ── the panel ───────────────────────────────────────────────────────────── */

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
    <div className="in-dial">
      <label htmlFor={id} className="in-dial-label">
        {label}
      </label>
      <output htmlFor={id} className="in-dial-value">
        <bdi dir="ltr">
          {format(value)}
          {unit ? <span className="in-dial-unit"> {unit}</span> : null}
        </bdi>
      </output>
      <input id={id} className="in-dial-input" type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.currentTarget.value))} />
    </div>
  );
}

function Readout({ items }: { items: { label: string; value: string; note?: string }[] }) {
  return (
    <dl className="in-readout">
      {items.map((it) => (
        <div key={it.label}>
          <dt>{it.label}</dt>
          <dd>
            <bdi dir="ltr">{it.value}</bdi>
            {it.note ? <span className="in-readout-note">{it.note}</span> : null}
          </dd>
        </div>
      ))}
    </dl>
  );
}

export function Module({
  id,
  num,
  title,
  active,
  onSelect,
  children,
}: {
  id: ModuleId;
  num: string;
  title: string;
  active: boolean;
  onSelect: (id: ModuleId) => void;
  children?: ReactNode;
}) {
  const { t } = useTranslation('c-deeplink');
  const hid = useId();
  return (
    <section className="in-module" data-active={active || undefined} aria-labelledby={hid} onFocusCapture={() => onSelect(id)}>
      <header className="in-module-head">
        <span className="in-module-num">{num}</span>
        <h3 id={hid} className="in-module-title">
          {title}
        </h3>
        <button
          type="button"
          className="in-select"
          aria-pressed={active}
          onClick={(e) => {
            onSelect(id);
            // Under 900px the screen is above the panels: bring it into view so the result is seen.
            if (window.matchMedia('(max-width: 899px)').matches) {
              const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
              e.currentTarget.closest('.in')?.querySelector('.in-stage')?.scrollIntoView({ block: 'nearest', behavior: still ? 'auto' : 'smooth' });
            }
          }}
        >
          {active ? t('inst.on-screen', { defaultValue: 'On screen' }) : t('inst.show', { defaultValue: 'Show on screen' })}
        </button>
      </header>
      {children}
    </section>
  );
}

export function InstrumentPage() {
  const { t } = useTranslation('c-deeplink');
  const [active, setActive] = useState<ModuleId>('itr');
  const [itr, setItr] = useState({ n: 4, p: 0.85, secs: 3 });
  const [nyq, setNyq] = useState({ fs: 30, f: 7 });
  const [noise, setNoise] = useState({ r: 100, temp: 310, bw: 10 });
  const [chance, setChance] = useState({ n: 60, k: 2 });
  const [units, setUnits] = useState(32);
  const deferredUnits = useDeferredValue(units);
  const params: Params = useMemo(() => ({ itr, nyq, noise, chance, dec: { units: deferredUnits } }), [itr, nyq, noise, chance, deferredUnits]);
  const scene = useMemo(() => buildScene(active, params), [active, params]);

  // The waterfall keeps the last settings of the module on the screen; a new module starts a clean one.
  // It opens with a run-in: the rate curve as accuracy P was brought up from chance, newest on top.
  const [rows, setRows] = useState<Float32Array[]>(() =>
    Array.from({ length: HISTORY - 1 }, (_, i) => buildScene('itr', { itr: { n: 4, p: 0.86 - i * 0.014, secs: 3 } } as Params).main),
  );
  const lastId = useRef<ModuleId>(active);
  useEffect(() => {
    setRows((prev) => {
      const base = lastId.current === scene.id ? prev : [];
      lastId.current = scene.id;
      return [scene.main, ...base].slice(0, HISTORY);
    });
  }, [scene]);

  const bits = wolpawBits(itr.n, itr.p);
  const atChance = itr.p <= chanceAccuracy(itr.n);
  const vNoise = thermalNoiseVrms(noise.r * 1e3, noise.temp, noise.bw * 1e3) * 1e6;
  const thr = chanceThreshold(chance.n, chance.k);
  const alias = aliasFrequency(nyq.f, nyq.fs);
  const nyqOk = satisfiesNyquist(nyq.fs, nyq.f);

  const headline: Record<ModuleId, { label: string; value: string; unit: string }> = {
    itr: { label: t('inst.itr.title', { defaultValue: 'Information transfer rate' }), value: bitsPerMinute(itr.n, itr.p, itr.secs).toFixed(1), unit: 'bit/min' },
    nyq: { label: t('inst.nyq.title', { defaultValue: 'Sampling and aliasing' }), value: alias.toFixed(2), unit: 'kHz' },
    noise: { label: t('inst.noise.title', { defaultValue: 'Thermal noise floor' }), value: vNoise.toFixed(2), unit: 'µV rms' },
    chance: { label: t('inst.chance.title', { defaultValue: 'Chance level for a finite test set' }), value: (thr * 100).toFixed(1), unit: '%' },
    dec: { label: t('inst.explorer.title', { defaultValue: 'Decoder explorer' }), value: `${units}`, unit: t('inst.units-unit', { defaultValue: 'units' }) },
  };
  const h = headline[active];

  return (
    <div className="in">
      <TitleBand
        className="in-head"
        size="sm"
        align="end"
        title={<span className="dl-sc in-h1">{t('inst.title-2', { defaultValue: 'The instrument' })}</span>}
        lede={t('inst.lede-2', {
          defaultValue:
            'The calculations the co-scientist runs most often, wired to one screen. Turn a dial and the trace and the waterfall follow. Each module states its formula and its assumptions; none of them is a measurement.',
        })}
      />

      <div className="in-bench">
        <div className="in-stage">
          <Screen scene={scene} rows={rows} label={h.label} value={h.value} unit={h.unit} />
        </div>

        <div className="in-panel">
          <Module id="itr" num="01" title={t('inst.itr.title', { defaultValue: 'Information transfer rate' })} active={active === 'itr'} onSelect={setActive}>
            <MathBlock label={t('inst.itr.eq', { defaultValue: 'Wolpaw bits per selection' })} narrow={<WolpawItrNarrow />}>
              <WolpawItr />
            </MathBlock>
            <MathBlock label={t('inst.itr.eq-rate', { defaultValue: 'Bits per minute' })}>
              <ItrRate />
            </MathBlock>
            <div className="in-dials">
              <Dial label={t('inst.itr.n', { defaultValue: 'Targets, N' })} value={itr.n} min={2} max={64} step={1} onChange={(n) => setItr({ ...itr, n })} />
              <Dial label={t('inst.itr.p', { defaultValue: 'Accuracy, P' })} value={itr.p} min={0} max={1} step={0.01} onChange={(p) => setItr({ ...itr, p })} format={(v) => `${Math.round(v * 100)}%`} />
              <Dial label={t('inst.itr.t', { defaultValue: 'Time per selection, T' })} value={itr.secs} min={0.5} max={20} step={0.5} unit="s" onChange={(secs) => setItr({ ...itr, secs })} />
            </div>
            <Readout
              items={[
                { label: t('inst.itr.bits', { defaultValue: 'Bits per selection' }), value: bits.toFixed(3) },
                { label: t('inst.itr.bpm', { defaultValue: 'Bits per minute' }), value: bitsPerMinute(itr.n, itr.p, itr.secs).toFixed(1) },
                {
                  label: t('inst.itr.chance', { defaultValue: 'Chance accuracy' }),
                  value: `${(chanceAccuracy(itr.n) * 100).toFixed(1)}%`,
                  note: atChance ? t('inst.itr.warn', { defaultValue: 'WARN: at or below chance, no information.' }) : undefined,
                },
              ]}
            />
            <p className="in-note">
              {t('inst.itr.assume', {
                defaultValue:
                  'The formula assumes equally likely targets, errors spread evenly over the wrong targets, and no time spent correcting them. Real interfaces break all three, which is why the co-scientist reports the assumptions with the number (Wolpaw et al. 2002; Yuan et al. 2013).',
              })}
            </p>
            <Sources ids={['wolpaw2002', 'yuan2013']} />
          </Module>

          <Module id="nyq" num="02" title={t('inst.nyq.title', { defaultValue: 'Sampling and aliasing' })} active={active === 'nyq'} onSelect={setActive}>
            <MathBlock label={t('inst.nyq.eq', { defaultValue: 'Nyquist condition' })}>
              <Nyquist />
            </MathBlock>
            <MathBlock label={t('inst.nyq.eq-alias', { defaultValue: 'Alias frequency' })}>
              <AliasFold />
            </MathBlock>
            <div className="in-dials">
              <Dial label={t('inst.nyq.fs', { defaultValue: 'Sampling rate, fₛ' })} value={nyq.fs} min={1} max={40} step={0.5} unit="kHz" onChange={(fs) => setNyq({ ...nyq, fs })} />
              <Dial label={t('inst.nyq.f', { defaultValue: 'Highest frequency, f' })} value={nyq.f} min={0.1} max={20} step={0.1} unit="kHz" onChange={(f) => setNyq({ ...nyq, f })} />
            </div>
            <Readout
              items={[
                {
                  label: t('inst.nyq.ok', { defaultValue: 'Nyquist satisfied' }),
                  value: nyqOk ? t('inst.yes', { defaultValue: 'Yes' }) : t('inst.no', { defaultValue: 'No' }),
                  note: nyqOk ? undefined : t('inst.nyq.warn', { defaultValue: 'WARN: the signal folds back.' }),
                },
                { label: t('inst.nyq.alias', { defaultValue: 'Appears at' }), value: `${alias.toFixed(2)} kHz` },
              ]}
            />
            <p className="in-note">
              {t('inst.nyq.note', {
                defaultValue:
                  'Extracellular spike waveforms carry energy up to several kilohertz, so spike-band recordings are commonly sampled near 30 kHz. An anti-aliasing filter must remove what lies above half the sampling rate before sampling; afterwards it cannot be told apart from real signal (Shannon 1949).',
              })}
            </p>
            <Sources ids={['shannon1949']} />
          </Module>

          <Module id="noise" num="03" title={t('inst.noise.title', { defaultValue: 'Thermal noise floor' })} active={active === 'noise'} onSelect={setActive}>
            <MathBlock label={t('inst.noise.eq', { defaultValue: 'Johnson–Nyquist noise' })}>
              <ThermalNoise />
            </MathBlock>
            <MathBlock label={t('inst.noise.eq-q', { defaultValue: 'Ideal quantisation SNR of an N-bit converter' })} caption={t('inst.noise.eq-q-cap', { defaultValue: '12 bits: {{v}} dB. Real converters fall short of it.', v: quantisationSnrDb(12).toFixed(1) })}>
              <QuantisationSnr />
            </MathBlock>
            <div className="in-dials">
              <Dial label={t('inst.noise.r', { defaultValue: 'Resistance, R' })} value={noise.r} min={1} max={2000} step={1} unit="kΩ" onChange={(r) => setNoise({ ...noise, r })} />
              <Dial label={t('inst.noise.temp', { defaultValue: 'Temperature, T' })} value={noise.temp} min={270} max={320} step={1} unit="K" onChange={(temp) => setNoise({ ...noise, temp })} />
              <Dial label={t('inst.noise.bw', { defaultValue: 'Bandwidth, Δf' })} value={noise.bw} min={0.1} max={20} step={0.1} unit="kHz" onChange={(bw) => setNoise({ ...noise, bw })} />
            </div>
            <Readout items={[{ label: t('inst.noise.v', { defaultValue: 'RMS noise voltage' }), value: `${vNoise.toFixed(2)} µV` }]} />
            <p className="in-note">
              {t('inst.noise.note', {
                defaultValue:
                  'This is the floor set by the real part of the electrode impedance alone. Amplifier noise, biological background activity and interference add to it, so measured noise is higher.',
              })}
            </p>
          </Module>

          <Module id="chance" num="04" title={t('inst.chance.title', { defaultValue: 'Chance level for a finite test set' })} active={active === 'chance'} onSelect={setActive}>
            <MathBlock label={t('inst.chance.eq', { defaultValue: 'Binomial chance threshold' })} narrow={<ChanceThresholdNarrow />}>
              <ChanceThreshold />
            </MathBlock>
            <div className="in-dials">
              <Dial label={t('inst.chance.n', { defaultValue: 'Test trials, n' })} value={chance.n} min={10} max={1000} step={10} onChange={(n) => setChance({ ...chance, n })} />
              <Dial label={t('inst.chance.k', { defaultValue: 'Classes' })} value={chance.k} min={2} max={10} step={1} onChange={(k) => setChance({ ...chance, k })} />
            </div>
            <Readout
              items={[
                { label: t('inst.chance.naive', { defaultValue: 'Naive chance' }), value: `${(100 / chance.k).toFixed(1)}%` },
                { label: t('inst.chance.thr', { defaultValue: 'Accuracy needed (p < 0.05)' }), value: `${(thr * 100).toFixed(1)}%` },
              ]}
            />
            <p className="in-note">
              {t('inst.chance.note', {
                defaultValue:
                  'With few trials, a classifier can beat 1/classes by luck. The threshold is the smallest accuracy whose one-sided binomial tail probability under chance is below 5% (Combrisson & Jerbi 2015). It assumes independent trials and balanced classes.',
              })}
            </p>
            <Sources ids={['combrisson2015']} />
          </Module>

          <Module id="dec" num="05" title={t('inst.explorer.title', { defaultValue: 'Decoder explorer' })} active={active === 'dec'} onSelect={setActive}>
            <p className="in-note">
              {t('inst.explorer.lede', {
                defaultValue:
                  'Change the number of recorded units and the Kalman decoder is refitted on a new simulated population. Fewer units, noisier decoding; the R² in the caption is computed on held-out data each time.',
              })}
            </p>
            <div className="in-dials">
              <Dial label={t('inst.explorer.units', { defaultValue: 'Recorded units' })} value={units} min={4} max={96} step={4} onChange={setUnits} />
            </div>
            <KalmanFigure n="IV.2" units={deferredUnits} />
          </Module>
        </div>
      </div>

      <section className="in-curves" aria-label={t('inst.figs-title', { defaultValue: 'What the dials trace out' })}>
        <ItrFigure n="IV.1" />
        <p className="in-next">
          <DlLink to="/deeplink/methods">{t('inst.next-methods', { defaultValue: 'Methods' })}</DlLink>
          {' · '}
          <DlLink to="/deeplink/capabilities/closed-loop-simulation">{t('inst.next-cl', { defaultValue: 'Closed-loop simulation' })}</DlLink>
        </p>
      </section>
    </div>
  );
}
