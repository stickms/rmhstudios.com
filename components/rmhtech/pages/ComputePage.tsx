/**
 * Compute: the budget calculator as a product page on the kit (kit.tsx). A launch line, then the calculator on the stage
 * (the keys in one tile, the nomogram and the seven outputs beside them), the seven rungs as a ruled table on white, the
 * formula as three equation tiles with the three ways the count runs low, and the close.
 *
 * The nomogram: on a logarithmic ruler a product is a sum of lengths, so the cost of a simulation is read off by laying
 * the factors end to end. Two chains (synaptic events, neuron updates) end at two partial answers on one FLOP/s scale
 * and their sum is marked. The chain's ends are handles you can drag; the same four quantities are number fields and
 * log sliders in the keys tile, and the seven outputs are a readout. Server HTML renders the Potjans-Diesmann defaults
 * complete. Direct manipulation, no easing, nothing moves at rest; under Still only the kit's arrivals are dropped.
 */
import { useId, useRef, useState } from 'react';
import type { PointerEvent as ReactPointerEvent } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useRungText } from '../rungs';
import { AiPage } from '../Shell';
import { Band, Chevron, Cta, Hero, SectionHead, Tile, Tiles } from '../kit';
import { Eq, Mi, Mn, Mo, Sub } from '../Math';
import { Pow } from '../Pow';
import { COMPUTE_DEFAULTS, RUNGS, estimateCompute, formatSi, rungEstimate } from '@/lib/adaptive-intelligence/compute';
import type { ComputeInput } from '@/lib/adaptive-intelligence/compute';
import './compute.css';


type Key = keyof ComputeInput;

const lg = (v: number) => (v > 0 && Number.isFinite(v) ? Math.log10(v) : 0);
/** Three significant figures, so a drag does not leave 14 digits in a field. */
const sig3 = (n: number) => Number(n.toPrecision(3));

function NumberField({
  k,
  label,
  value,
  onChange,
  slider,
}: {
  k: Key;
  label: string;
  value: number;
  onChange: (k: Key, v: number) => void;
  /** Log slider range as [min exponent, max exponent]. */
  slider?: readonly [number, number];
}) {
  const id = useId();
  return (
    <div className="cp-field">
      <label htmlFor={id}>{label}</label>
      {/* ui-handrolled-ok: a calculator key, a number field set in the keys tile's own type and well */}
      <input
        id={id}
        name={k}
        type="number"
        inputMode="decimal"
        min={0}
        step="any"
        value={Number.isFinite(value) ? value : ''}
        onChange={(e) => onChange(k, e.target.value === '' ? NaN : Number(e.target.value))}
      />
      {slider ? (
        // ui-handrolled-ok: a log-scale slider paired with the field above; the shared Slider is linear
        <input
          className="cp-range"
          type="range"
          aria-label={label}
          min={slider[0]}
          max={slider[1]}
          step={0.01}
          value={Math.min(slider[1], Math.max(slider[0], lg(value)))}
          onChange={(e) => onChange(k, sig3(10 ** Number(e.target.value)))}
        />
      ) : null}
    </div>
  );
}

/* ── the nomogram ─────────────────────────────────────────────────────────── */

const LO = -2;
const HI = 18;
const ROW = 46;

interface Seg {
  id: string;
  /** What the bar is, as a label. */
  label: string;
  from: number;
  len: number;
  /** The quantity a handle on its end sets. */
  handle?: Key;
}

function Nomogram({
  v,
  wide,
  labels,
  onSet,
}: {
  v: ComputeInput;
  wide: boolean;
  labels: Record<string, string>;
  onSet: (k: Key, n: number) => void;
}) {
  const W = wide ? 760 : 360;
  const m = { l: wide ? 20 : 12, r: wide ? 24 : 14 };
  const X = (e: number) => m.l + ((e - LO) / (HI - LO)) * (W - m.l - m.r);
  const eFromX = (x: number) => LO + ((x - m.l) / (W - m.l - m.r)) * (HI - LO);
  const svg = useRef<SVGSVGElement>(null);
  const drag = useRef<{ key: Key; seg: string } | null>(null);
  const nN = lg(v.neurons);
  const nK = lg(v.synapsesPerNeuron);
  const nR = lg(v.rateHz);
  const nFs = lg(v.flopPerEvent);
  const nUpd = lg(1000 / v.dtMs);
  const nFn = lg(v.flopPerUpdate);
  const hasEvents = v.synapsesPerNeuron > 0 && v.rateHz > 0;
  const segs: Seg[] = [
    { id: 'n', label: labels.n, from: 0, len: nN, handle: 'neurons' },
    { id: 'k', label: labels.k, from: nN, len: nK, handle: 'synapsesPerNeuron' },
    { id: 'r', label: labels.r, from: nN + nK, len: nR, handle: 'rateHz' },
    { id: 'fs', label: labels.fs, from: nN + nK + nR, len: nFs },
    { id: 'n2', label: labels.n, from: 0, len: nN, handle: 'neurons' },
    { id: 'u', label: labels.u, from: nN, len: nUpd, handle: 'dtMs' },
    { id: 'fn', label: labels.fn, from: nN + nUpd, len: nFn },
  ];
  const e = estimateCompute(v);
  const endEvents = nN + nK + nR + nFs;
  const endUpdates = nN + nUpd + nFn;
  const total = lg(e.flopPerSecond);
  const rowY = (i: number) => 30 + i * ROW + (i >= 4 ? 18 : 0);
  const axisY = rowY(7) + 6;
  const H = axisY + 54;
  const ticks: number[] = [];
  for (let d = LO; d <= HI; d++) ticks.push(d);

  const pointerX = (ev: ReactPointerEvent) => {
    const el = svg.current!;
    const pt = el.createSVGPoint();
    pt.x = ev.clientX;
    pt.y = ev.clientY;
    const p = pt.matrixTransform(el.getScreenCTM()!.inverse());
    return p.x;
  };
  const apply = (ev: ReactPointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const x = Math.min(HI, Math.max(LO, eFromX(pointerX(ev))));
    let value = 0;
    if (d.key === 'neurons') value = 10 ** Math.min(11, Math.max(0, x));
    if (d.key === 'synapsesPerNeuron') value = 10 ** Math.min(5, Math.max(0, x - nN));
    if (d.key === 'rateHz') value = 10 ** Math.min(2, Math.max(-1, x - nN - nK));
    if (d.key === 'dtMs') value = 1000 / 10 ** Math.min(5, Math.max(1, x - nN));
    onSet(d.key, sig3(d.key === 'neurons' || d.key === 'synapsesPerNeuron' ? Math.round(value) || 1 : value));
  };

  return (
    <svg
      ref={svg}
      className={`cp-nomo ${wide ? 'cp-nomo--wide' : 'cp-nomo--tall'}`}
      viewBox={`0 0 ${W} ${H}`}
      role="img"
      aria-label={labels.alt}
      style={{ direction: 'ltr' }}
    >
      {ticks.map((d) => (
        <line key={d} className={d % 3 === 0 ? 'cp-gl cp-gl--major' : 'cp-gl'} x1={X(d)} x2={X(d)} y1={14} y2={axisY} />
      ))}
      {segs.map((s, i) => {
        const a = X(Math.min(s.from, s.from + s.len));
        const b = X(Math.max(s.from, s.from + s.len));
        const y = rowY(i);
        const flip = b > W - 170;
        const dead = (s.id === 'k' || s.id === 'r' || s.id === 'fs') && !hasEvents;
        return (
          <g key={s.id} className={dead ? 'cp-seg cp-seg--dead' : 'cp-seg'}>
            <text className="cp-lab" x={flip ? Math.max(b, 8 + s.label.length * 8) : a} y={y - 7} textAnchor={flip ? 'end' : 'start'}>
              {s.label}
            </text>
            <rect className={s.id === 'n2' ? 'cp-bar cp-bar--n' : `cp-bar cp-bar--${s.id}`} x={a} y={y} width={Math.max(2, b - a)} height={14} />
          </g>
        );
      })}
      {/* handles on the bars whose end sets a quantity */}
      {segs.map((s, i) =>
        s.handle ? (
          <g
            key={`h${s.id}`}
            className="cp-handle"
            transform={`translate(${X(s.from + s.len)} ${rowY(i) + 7})`}
            onPointerDown={(ev) => {
              (ev.currentTarget as SVGGElement).setPointerCapture(ev.pointerId);
              drag.current = { key: s.handle!, seg: s.id };
            }}
            onPointerMove={apply}
            onPointerUp={() => (drag.current = null)}
            onPointerCancel={() => (drag.current = null)}
          >
            <circle className="cp-hit" r={22} />
            <circle className="cp-knob" r={8} />
          </g>
        ) : null,
      )}
      {/* the two partial answers and their sum, on the FLOP/s ruler */}
      {hasEvents ? (
        <line className="cp-lead" x1={X(endEvents)} x2={X(endEvents)} y1={rowY(3) + 14} y2={axisY} />
      ) : null}
      <line className="cp-lead" x1={X(endUpdates)} x2={X(endUpdates)} y1={rowY(6) + 14} y2={axisY} />
      <line className="cp-axis" x1={X(LO)} x2={X(HI)} y1={axisY} y2={axisY} />
      {ticks
        .filter((d) => d >= 0 && d % 3 === 0)
        .map((d) => (
          <text key={d} className="cp-tick" x={X(d)} y={axisY + 17} textAnchor="middle">
            <Pow n={d} />
          </text>
        ))}
      <path className="cp-total" d={`M${X(total)} ${axisY + 1} l-7 12 h14 z`} />
      <text
        className="cp-total-t"
        x={Math.min(Math.max(X(total), 90), W - 90)}
        y={axisY + 40}
        textAnchor="middle"
      >
        {labels.sum} {formatSi(e.flopPerSecond, 'FLOP/s')}
      </text>
      {hasEvents ? (
        <text className="cp-part" x={Math.min(X(endEvents), W - 4)} y={rowY(3) + 32} textAnchor={X(endEvents) > W - 120 ? 'end' : 'middle'}>
          {formatSi(e.eventsPerSecond * v.flopPerEvent, 'FLOP/s')}
        </text>
      ) : null}
      <text className="cp-part" x={Math.min(X(endUpdates), W - 4)} y={rowY(6) + 32} textAnchor={X(endUpdates) > W - 120 ? 'end' : 'middle'}>
        {formatSi(e.updatesPerSecond * v.flopPerUpdate, 'FLOP/s')}
      </text>
    </svg>
  );
}

/* ── the page ─────────────────────────────────────────────────────────────── */

export default function ComputePage() {
  const { t } = useTranslation('c-rmhtech');
  const lf = useLocaleFormat();
  const text = useRungText();
  const pd = RUNGS.find((r) => r.id === 'microcircuit')!;
  const [v, setV] = useState<ComputeInput>({
    ...COMPUTE_DEFAULTS,
    neurons: pd.neurons,
    synapsesPerNeuron: pd.synapsesPerNeuron,
    rateHz: pd.rateHz,
    ranks: 64,
  });
  const set = (k: Key, n: number) => setV((cur) => ({ ...cur, [k]: n }));
  const valid = Object.values(v).every((x) => Number.isFinite(x) && x >= 0) && v.dtMs > 0 && v.neurons > 0;
  const e = valid ? estimateCompute(v) : null;
  const lab = {
    n: t('compute.nomo.n', { defaultValue: 'N neurons' }),
    k: t('compute.nomo.k', { defaultValue: '× K synapses each' }),
    r: t('compute.nomo.r', { defaultValue: '× r Hz = synaptic events per second' }),
    fs: t('compute.nomo.fs', { defaultValue: '× FLOP per event' }),
    u: t('compute.nomo.u', { defaultValue: '× 1000 / dt steps per second' }),
    fn: t('compute.nomo.fn', { defaultValue: '× FLOP per update' }),
    sum: t('compute.nomo.sum', { defaultValue: 'Sum' }),
    alt: t('compute.nomo.alt', {
      defaultValue:
        'A logarithmic ruler. Two chains of bars, each as long as the logarithm of a factor, laid end to end: synaptic events (neurons, synapses each, rate, FLOP per event) and neuron updates (neurons, steps per second, FLOP per update). Each chain ends at a partial answer on the FLOP per second scale, and their sum is marked. The readout below gives the same numbers in words.',
    }),
  };
  const out = (label: string, value: string, id: string) => (
    <div key={id} className="cp-out" data-out={id}>
      <dt>{label}</dt>
      <dd>{value}</dd>
    </div>
  );
  const neuronsLabel = t('compute.fly.neurons', { defaultValue: 'neurons' });
  const memLabel = t('compute.rung.mem', { defaultValue: 'Memory' });
  const flopLabel = t('compute.rung.flop', { defaultValue: 'Compute' });

  return (
    <AiPage id="compute" ground="paper">
      {/* ── the launch line ── */}
      <Band ground="paper" width="wide" className="cp-open" labelledBy="ai-h1">
        <Hero
          eyebrow={t('compute.hero.title', { defaultValue: 'Compute budget' })}
          title={t('compute.hero.title-2', { defaultValue: 'Size a brain simulation.' })}
          turn={t('compute.hero.turn', { defaultValue: 'Before it runs.' })}
          lede={t('compute.hero.line', {
            defaultValue:
              'Neurons, synapses, rate and time step in; memory, synaptic events, FLOP and communication out. The formula is on the page and every constant is yours to change.',
          })}
          actions={
            <>
              <a href="#calc" className="ai-btn">
                {t('compute.hero.go', { defaultValue: 'Open the calculator' })}
              </a>
              <a href="#formula" className="ai-more">
                {t('compute.hero.formula', { defaultValue: 'Read the formula' })}
                <Chevron />
              </a>
            </>
          }
        />
      </Band>

      {/* ── the calculator, on the stage ── */}
      <Band ground="screen" width="wide" id="calc" className="cp-calc" labelledBy="cp-calc-h">
        <SectionHead
          id="cp-calc-h"
          align="center"
          eyebrow={t('compute.calc.eyebrow', { defaultValue: 'The calculator' })}
          title={t('compute.calc.title', { defaultValue: 'Set the network.' })}
          turn={t('compute.calc.turn', { defaultValue: 'Read the cost.' })}
        />
        <div className="cp-stage">
          <section className="ai-tile cp-keys" data-tone="stage" data-rise="" aria-labelledby="calc-h">
            <h3 className="cp-h" id="calc-h">
              {t('compute.in.title', { defaultValue: 'Network and constants' })}
            </h3>
            <fieldset className="cp-group">
              <legend>{t('compute.grp.network', { defaultValue: 'Network' })}</legend>
              <NumberField
                k="neurons"
                label={t('compute.f.neurons', { defaultValue: 'Neurons, N' })}
                value={v.neurons}
                onChange={set}
                slider={[0, 11]}
              />
              <NumberField
                k="synapsesPerNeuron"
                label={t('compute.f.k', { defaultValue: 'Synapses per neuron, K' })}
                value={v.synapsesPerNeuron}
                onChange={set}
                slider={[0, 5]}
              />
              <NumberField
                k="rateHz"
                label={t('compute.f.rate', { defaultValue: 'Mean firing rate, r (Hz)' })}
                value={v.rateHz}
                onChange={set}
                slider={[-1, 2]}
              />
            </fieldset>
            <fieldset className="cp-group">
              <legend>{t('compute.grp.clock', { defaultValue: 'Clock' })}</legend>
              <NumberField
                k="dtMs"
                label={t('compute.f.dt', { defaultValue: 'Time step, dt (ms)' })}
                value={v.dtMs}
                onChange={set}
                slider={[-2, 0]}
              />
            </fieldset>
            <fieldset className="cp-group cp-group--two">
              <legend>{t('compute.grp.constants', { defaultValue: 'Constants' })}</legend>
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
            </fieldset>
            <p className="cp-note">
              {t('compute.note', {
                defaultValue:
                  'Starts at the Potjans–Diesmann microcircuit: 77,169 neurons, 3,900 synapses each, 3 Hz, 64 ranks.',
              })}
            </p>
          </section>

          <div className="cp-main">
            <section className="ai-tile cp-card" data-tone="stage" data-rise="" aria-labelledby="nomo-h">
              <div className="cp-card-words">
                <h3 className="cp-h" id="nomo-h">
                  {t('compute.nomo.title', { defaultValue: 'Read the cost as a length' })}
                </h3>
                <p className="cp-sub">
                  {t('compute.nomo.lede', {
                    defaultValue:
                      'On a logarithmic ruler, multiplying is adding lengths. Drag the end of a bar to change that factor. The two chains end at the cost of delivering events and the cost of advancing neurons; the triangle marks their sum.',
                  })}
                </p>
              </div>
              {valid ? (
                <div className="cp-nomo-box">
                  <Nomogram v={v} wide labels={lab} onSet={set} />
                  <Nomogram v={v} wide={false} labels={lab} onSet={set} />
                </div>
              ) : null}
              <p className="cp-foot">
                {t('compute.nomo.foot', {
                  defaultValue: 'One division is one decade. A first-order estimate, as the formula below says.',
                })}
              </p>
            </section>

            <section className="ai-tile cp-readout" data-tone="stage" data-rise="" aria-labelledby="out-h">
              <h3 className="cp-h" id="out-h">
                {t('compute.out.title', { defaultValue: 'Per second of biological time, in real time' })}
              </h3>
              {e ? (
                <dl className="cp-outs" aria-live="polite">
                  {out(t('compute.o.flops', { defaultValue: 'Compute' }), formatSi(e.flopPerSecond, 'FLOP/s'), 'f')}
                  {out(t('compute.o.memory', { defaultValue: 'Memory' }), formatSi(e.memoryBytes, 'B'), 'm')}
                  {out(t('compute.o.synapses', { defaultValue: 'Synapses' }), formatSi(e.synapses, ''), 's')}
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
                  {out(t('compute.o.spikes', { defaultValue: 'Spikes' }), formatSi(e.spikesPerSecond, '/s'), 'k')}
                  {out(
                    t('compute.o.comm', { defaultValue: 'Spike communication' }),
                    formatSi(e.commBytesPerSecond, 'B/s'),
                    'c',
                  )}
                </dl>
              ) : (
                <p role="status" className="cp-invalid">
                  {t('compute.invalid', { defaultValue: 'Enter non-negative numbers, and a time step above zero.' })}
                </p>
              )}
            </section>
          </div>
        </div>
      </Band>

      {/* ── the ladder, as a ruled table on white ── */}
      <Band ground="sheet" width="wide" className="cp-ladder" labelledBy="ladder-h">
        <SectionHead
          id="ladder-h"
          eyebrow={t('compute.fly.eyebrow', { defaultValue: 'Seven rungs' })}
          title={t('compute.fly.title', { defaultValue: 'The ladder, rung by rung' })}
          lede={t('compute.fly.lede2', {
            defaultValue:
              'The same seven rungs as the home page, with the formula’s defaults. Set the keys to any rung and read it above.',
          })}
        />
        <div className="cp-scroll" data-rise="">
          <table className="cp-table">
            <caption className="ai-sr">{t('compute.fly.title', { defaultValue: 'The ladder, rung by rung' })}</caption>
            <thead>
              <tr>
                <th scope="col">{t('compute.rung.name', { defaultValue: 'Rung' })}</th>
                <th scope="col">{neuronsLabel}</th>
                <th scope="col">{memLabel}</th>
                <th scope="col">{flopLabel}</th>
                <th scope="col">
                  <span className="ai-sr">{t('compute.rung.set', { defaultValue: 'Set the keys' })}</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {RUNGS.map((r) => {
                const re = rungEstimate(r);
                return (
                  <tr key={r.id}>
                    <th scope="row">
                      <span className="cp-rung">{text[r.id].name}</span>
                      <span className="cp-today">{text[r.id].today}</span>
                    </th>
                    <td data-label={neuronsLabel}>
                      {r.approximate ? '≈ ' : ''}
                      {lf.number(r.neurons)}
                    </td>
                    <td data-label={memLabel}>{formatSi(re.memoryBytes, 'B')}</td>
                    <td data-label={flopLabel}>{formatSi(re.flopPerSecond, 'FLOP/s')}</td>
                    <td>
                      {/* ui-handrolled-ok: a calculator key that loads a rung into the keys tile, set as the scheme's ghost pill */}
                      <button
                        type="button"
                        className="ai-btn ai-btn--ghost cp-key"
                        aria-label={t('compute.rung.setfor', {
                          defaultValue: 'Set the keys to {{name}}',
                          name: text[r.id].name,
                        })}
                        onClick={() =>
                          setV((cur) => ({
                            ...cur,
                            neurons: r.neurons,
                            synapsesPerNeuron: r.synapsesPerNeuron,
                            rateHz: r.rateHz,
                            dtMs: 0.1,
                            ranks: 1,
                          }))
                        }
                      >
                        {t('compute.rung.set', { defaultValue: 'Set the keys' })}
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </Band>

      {/* ── the formula: three equations, three limits ── */}
      <Band ground="paper" width="wide" id="formula" className="cp-formula" labelledBy="formula-h">
        <SectionHead
          id="formula-h"
          eyebrow={t('compute.formula.eyebrow', { defaultValue: 'The arithmetic' })}
          title={t('compute.formula.title', { defaultValue: 'The formula' })}
          lede={t('compute.formula.lede', {
            defaultValue:
              'A first-order count for a clock-driven point-neuron network. Cost has two parts: advancing every neuron every step, and delivering every synaptic event.',
          })}
        />
        <Tiles className="cp-eqs">
          <Tile
            span={12}
            className="cp-eq-tile"
            eyebrow={<span aria-hidden="true">{t('compute.eq.flops', { defaultValue: 'Compute per second' })}</span>}
          >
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
          </Tile>
          <Tile
            span={6}
            className="cp-eq-tile"
            eyebrow={<span aria-hidden="true">{t('compute.eq.memory', { defaultValue: 'Memory' })}</span>}
          >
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
          </Tile>
          <Tile
            span={6}
            className="cp-eq-tile"
            eyebrow={<span aria-hidden="true">{t('compute.eq.comm', { defaultValue: 'Spike communication' })}</span>}
          >
            <Eq label={t('compute.eq.comm', { defaultValue: 'Spike communication' })}>
              <Sub b="B" s="c" />
              <Mo c="=" />
              <mi>N</mi>
              <mi>r</mi>
              <Sub b="b" s="m" />
              <mi mathvariant="normal">min</mi>
              <mo>(</mo>
              <mtext>ranks</mtext>
              <mo>,</mo>
              <mi>K</mi>
              <mo>)</mo>
            </Eq>
          </Tile>
        </Tiles>
        <div className="cp-limits">
          <SectionHead
            id="cp-why-h"
            level={3}
            title={t('compute.why.title', { defaultValue: 'Three limits of the count' })}
          />
          <ol className="cp-why" aria-labelledby="cp-why-h">
            <li data-rise="">
              {t('compute.why.1', {
                defaultValue:
                  'It assumes every spike is sent to as many ranks as it has targets, capped at the number of ranks. Real simulators compress this; the number is an upper bound.',
              })}
            </li>
            <li data-rise="">
              {t('compute.why.2', {
                defaultValue:
                  'It counts arithmetic, not time. Spiking networks are bound by memory bandwidth and communication latency far more than by FLOP, so the real cost of a run is higher than the FLOP figure suggests.',
              })}
            </li>
            <li data-rise="">
              {t('compute.why.3', {
                defaultValue:
                  'It prices a point-neuron model. A multi-compartment model multiplies the per-neuron cost by its number of compartments.',
              })}
            </li>
          </ol>
        </div>
      </Band>

      {/* ── the close ── */}
      <Band ground="screen" width="base" className="cp-close" labelledBy="cp-close-h">
        <Cta
          id="cp-close-h"
          title={t('compute.close.title', { defaultValue: 'The count comes first.' })}
          turn={t('compute.close.turn', { defaultValue: 'The run is the test.' })}
          body={t('compute.close.body', {
            defaultValue:
              'The Emulator prices every run in memory, FLOP and communication before it spends any compute, then runs it and records it in the Ledger.',
          })}
          actions={
            <>
              <Link to="/adaptive-intelligence/emulator" className="ai-btn">
                {t('compute.close.emulator', { defaultValue: 'Watch a run' })}
              </Link>
              <Link to="/adaptive-intelligence/neuromorphic" className="ai-btn ai-btn--ghost">
                {t('compute.close.neuro', { defaultValue: 'See the chips' })}
              </Link>
            </>
          }
        />
      </Band>
    </AiPage>
  );
}
