/**
 * Adaptive Intelligence: the index. One axis of neuron counts, from a single cell to a human brain, that the reader
 * scrolls down while an odometer reads the number of neurons in view. The axis is a decade ruler hung at the inline-start
 * edge; the seven rungs sit along it, each indented by the log of its neuron count; the compute each rung needs is
 * computed from lib/adaptive-intelligence/compute.ts with the assumptions shown. The page opens in memory of Steve Jobs
 * (keynote/Memorial); the lab's first screen is Cajal's plate of two Purkinje cells and the number 1; it closes on the
 * keynote hall (keynote/KeynoteHall).
 *
 * Still path (reduced motion, or the Globe motion setting): the ruler and number are static, the number is the human
 * figure, all seven readouts are on the page at rest, nothing is armed or pinned.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { RUNGS, formatSi, rungEstimate } from '@/lib/adaptive-intelligence/compute';
import { BRUNEL_MINI, brunelRaster, hhRun } from '@/lib/adaptive-intelligence/neuro';
import type { Raster } from '@/lib/adaptive-intelligence/neuro';
import { AiPage } from '../Shell';
import { PlateFigure, SpikeRule } from '../SpikeRule';
import { Odometer, ODO_WHEELS, setOdometer } from '../Odometer';
import { Plot } from '../plot';
import { useReveal } from '../motion/useReveal';
import { useStill } from '../motion/prefers';
import { useRungText } from '../rungs';
import { useSimulations } from '../simulations';
import { Memorial } from '../keynote/Memorial';
import { KeynoteHall } from '../keynote/KeynoteHall';
import './home.css';

const SORTED = [...RUNGS].sort((a, b) => a.neurons - b.neurons);
const LOGS = SORTED.map((r) => Math.log10(r.neurons));
const HUMAN = SORTED[SORTED.length - 1]!.neurons;
/** Position on the axis, 0 to 1, rounded so the server and the browser print the same string. */
const fr = (x: number) => String(Math.round(x * 1e4) / 1e4);
const fOf = (n: number) => fr(Math.log10(n) / ODO_WHEELS);
const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/* ── the ruler ───────────────────────────────────────────────────────────── */

function Ruler() {
  const decades = Array.from({ length: ODO_WHEELS + 1 }, (_, k) => k);
  return (
    <aside className="ai-ruler" aria-hidden="true">
      <div className="ai-ruler-track">
        {decades.map((k) => (
          <span
            key={k}
            className="ai-tick"
            data-major={k % 3 === 0 ? '' : undefined}
            style={{ '--f': fr(k / ODO_WHEELS) } as never}
          >
            <span className="ai-tick-label">
              10<sup>{k}</sup>
            </span>
          </span>
        ))}
        {decades
          .slice(0, ODO_WHEELS)
          .flatMap((k) =>
            [2, 3, 4, 5, 6, 7, 8, 9].map((m) => (
              <span
                key={`${k}-${m}`}
                className="ai-tick ai-tick--minor"
                style={{ '--f': fr((k + Math.log10(m)) / ODO_WHEELS) } as never}
              />
            )),
          )}
        {SORTED.map((r) => (
          <span key={r.id} className="ai-ruler-rung" style={{ '--f': fOf(r.neurons) } as never} />
        ))}
        <span className="ai-ruler-marker" />
      </div>
    </aside>
  );
}

/* ── first screen ────────────────────────────────────────────────────────── */

function Hero() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="ai-hero" aria-labelledby="ai-h1">
      <div className="ai-hero-text">
        <p className="ai-kicker">{t('home.eyebrow', { defaultValue: 'A brain-simulation lab' })}</p>
        <h1 id="ai-h1" className="ai-h1">
          {t('home.hero-heading-count', { defaultValue: 'Eighty-six billion neurons.' })}{' '}
          <em>{t('home.hero-we-one', { defaultValue: 'We start with one.' })}</em>
        </h1>
        <SpikeRule />
        <p className="ai-lede">
          {t('home.hero-sub', {
            defaultValue:
              'One brain, simulated one spike at a time. We build software that runs nervous systems on computers, and an Emulator that proposes, runs and validates the simulations, with every run recorded so anyone can repeat it.',
          })}
        </p>
        <p className="ai-hero-links">
          <Link to="/adaptive-intelligence/emulator" className="ai-btn">
            {t('home.see-emulator', { defaultValue: 'Watch a run' })}
          </Link>
          <Link to="/adaptive-intelligence/compute" className="ai-textlink">
            {t('home.see-compute', { defaultValue: 'Size a simulation' })}
          </Link>
        </p>
      </div>
      <PlateFigure
        className="ai-plate"
        label={t('home.plate.label', { defaultValue: 'Fig. 1 · Ch. 1' })}
        src="/images/adaptive-intelligence/cajal-purkinje.webp"
        alt={t('home.plate.alt', {
          defaultValue:
            'Cajal’s ink drawing of two Purkinje cells, each a dark cell body with a dense fan of branches above it, among small granule cells.',
        })}
        width={437}
        height={694}
        eager
        source={t('home.plate.caption-2', {
          defaultValue:
            'Purkinje cells (A) and granule cells (B) of the pigeon cerebellum. Santiago Ramón y Cajal, 1899. Instituto Cajal, Madrid. Public domain.',
        })}
      />
      <div className="ai-hero-count">
        <Odometer className="ai-odo--hero" />
        <p className="ai-hero-unit">
          <span className="ai-hero-unit-n ai-live-only">
            {t('home.count.label', { defaultValue: 'neurons in view' })}
          </span>
          <span className="ai-hero-unit-n ai-still-only">
            {t('home.count.still', { defaultValue: 'neurons in a human brain, the last rung below' })}
          </span>
          <span className="ai-hero-unit-hint ai-live-only">
            {t('home.count.hint', {
              defaultValue: 'One, on the plate above. Scroll, and the ruler counts up to a human brain.',
            })}
          </span>
        </p>
      </div>
    </section>
  );
}

/* ── the ladder ──────────────────────────────────────────────────────────── */

function Ladder() {
  const { t } = useTranslation('c-rmhtech');
  const lf = useLocaleFormat();
  const text = useRungText();
  return (
    <section className="ai-ladder" aria-labelledby="ladder-h">
      <div className="ai-ladder-bar">
        <h2 id="ladder-h" className="ai-ladder-title">
          {t('home.ladder.title-2', { defaultValue: 'Eleven orders of magnitude, seven stops' })}
        </h2>
        <Odometer className="ai-odo--bar" />
        <span className="ai-sr">
          {t('home.count.sr', {
            defaultValue: 'The count runs from 1 neuron to 86 billion as you read down the page.',
          })}
        </span>
      </div>
      <ol className="ai-rungs">
        {SORTED.map((r) => {
          const e = rungEstimate(r);
          const k = Math.round(Math.log10(r.neurons));
          return (
            <li key={r.id} className="ai-rung" data-rung={r.id} data-rise="" style={{ '--f': fOf(r.neurons) } as never}>
              <p className="ai-rung-scale">
                <span>
                  10<sup>{k}</sup>
                </span>
                <span className="ai-rung-unit">{t('home.rung.neurons', { defaultValue: 'Neurons' })}</span>
              </p>
              <h3 className="ai-rung-name">{text[r.id].name}</h3>
              <p className="ai-rung-today">{text[r.id].today}</p>
              <dl className="ai-readout">
                <div>
                  <dt>{t('home.rung.neurons', { defaultValue: 'Neurons' })}</dt>
                  <dd>
                    {r.approximate ? '≈ ' : ''}
                    {lf.number(r.neurons)}
                  </dd>
                </div>
                <div>
                  <dt>{t('home.rung.memory', { defaultValue: 'Memory' })}</dt>
                  <dd>{formatSi(e.memoryBytes, 'B')}</dd>
                </div>
                <div>
                  <dt>{t('home.rung.flops', { defaultValue: 'Compute, real time' })}</dt>
                  <dd>{formatSi(e.flopPerSecond, 'FLOP/s')}</dd>
                </div>
              </dl>
              <p className="ai-rung-src">
                {text[r.id].source}
                {r.neurons === 1 ? null : text[r.id].source ? ' · ' : ''}
                {r.neurons === 1
                  ? null
                  : r.kSource === 'assumed'
                    ? t('home.rung.k-assumed', {
                        defaultValue: 'synapses per neuron is an assumption: {{k}}',
                        k: lf.number(r.synapsesPerNeuron),
                      })
                    : t('home.rung.k-model', {
                        defaultValue: 'synapses per neuron from the model: {{k}}',
                        k: lf.number(r.synapsesPerNeuron),
                      })}
              </p>
            </li>
          );
        })}
      </ol>
    </section>
  );
}

function Constants() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="ai-constants" data-rise="">
      <h2 className="ai-h2">{t('home.constants.title', { defaultValue: 'One formula, stated constants' })}</h2>
      <p className="ai-body">
        {t('home.ladder.lede', {
          defaultValue:
            'Memory and compute above come from one formula with stated constants: 10 FLOP per neuron update at 0.1 ms, 10 FLOP and 8 bytes per synapse, 64 bytes per neuron. It is a count, not a benchmark, and it prices a point-neuron model. The human figure is what that model would cost, not what a brain needs.',
        })}
      </p>
      <p>
        <Link to="/adaptive-intelligence/compute" className="ai-textlink">
          {t('home.ladder.link', { defaultValue: 'Change the constants in the calculator' })}
        </Link>
      </p>
    </section>
  );
}

/* ── two small live figures ──────────────────────────────────────────────── */

function RasterPlot({ raster }: { raster: Raster }) {
  const { t } = useTranslation('c-rmhtech');
  const W = 520;
  const Hh = 240;
  const from = raster.T - 200;
  const d = useMemo(() => {
    const exc: string[] = [];
    const inh: string[] = [];
    for (const [time, i] of raster.spikes) {
      if (time < from || i % 3 !== 0) continue;
      const x = 46 + ((time - from) / 200) * (W - 46 - 12);
      const y = 12 + (i / raster.n) * (Hh - 12 - 36);
      // inhibitory cells (the last fifth) are the second pen: indigo, with a longer tick
      if (i >= raster.nE) inh.push(`M${x.toFixed(1)} ${y.toFixed(1)}v3.4`);
      else exc.push(`M${x.toFixed(1)} ${y.toFixed(1)}v1.6`);
    }
    return { exc: exc.join(''), inh: inh.join('') };
  }, [raster, from]);
  return (
    <svg
      className="ai-plot"
      viewBox={`0 0 ${W} ${Hh}`}
      role="img"
      aria-label={t('home.raster.alt', {
        defaultValue: 'A spike raster: each tick is one spike of one simulated neuron, over 200 milliseconds.',
      })}
    >
      <g className="ai-plot-axis" aria-hidden="true">
        <line x1="46" x2={W - 12} y1={Hh - 36} y2={Hh - 36} />
        <line x1="46" x2="46" y1="12" y2={Hh - 36} />
        {[0, 100, 200].map((v) => (
          <text key={v} x={46 + (v / 200) * (W - 58)} y={Hh - 20} textAnchor="middle">
            {v}
          </text>
        ))}
        <text className="ai-plot-unit" x={(46 + W - 12) / 2} y={Hh - 4} textAnchor="middle">
          {t('home.raster.x', { defaultValue: 'time (ms)' })}
        </text>
        <text className="ai-plot-unit" transform="translate(11 100) rotate(-90)" textAnchor="middle">
          {t('home.raster.y', { defaultValue: 'neuron' })}
        </text>
      </g>
      <path className="ai-raster" d={d.exc} />
      <path className="ai-raster ai-raster--inh" d={d.inh} />
      <g className="ai-plot-axis" aria-hidden="true">
        <text x={W - 12} y="9" textAnchor="end" className="ai-raster-key">
          {t('home.raster.key', { defaultValue: 'excitatory · inhibitory (long, indigo)' })}
        </text>
      </g>
    </svg>
  );
}

function LiveFigures() {
  const { t } = useTranslation('c-rmhtech');
  const hh = useMemo(() => hhRun('rk4', 0.05, 10, 40), []);
  const [raster, setRaster] = useState<Raster | null>(null);
  useEffect(() => {
    // 1,000 neurons for 300 ms is a few tens of milliseconds of work: after paint, once.
    const run = () => setRaster(brunelRaster(BRUNEL_MINI));
    if (typeof requestIdleCallback === 'function') {
      const id = requestIdleCallback(run, { timeout: 1500 });
      return () => cancelIdleCallback(id);
    }
    const id = window.setTimeout(run, 200);
    return () => window.clearTimeout(id);
  }, []);
  return (
    <section className="ai-live" aria-labelledby="live-h">
      <h2 id="live-h" className="ai-h2" data-rise="">
        {t('home.live.title', { defaultValue: 'From one equation to a thousand cells' })}
      </h2>
      <div className="ai-live-grid">
        <figure data-rise="">
          <Plot
            xDomain={[0, 40]}
            yDomain={[-80, 50]}
            xTicks={[0, 10, 20, 30, 40]}
            yTicks={[-80, -40, 0, 40]}
            xLabel={t('home.hh.x', { defaultValue: 'time (ms)' })}
            yLabel={t('home.hh.y', { defaultValue: 'V (mV)' })}
            series={[{ x: hh.t, y: hh.v }]}
            label={t('home.hh.alt', {
              defaultValue: 'Repeated action potentials of the Hodgkin–Huxley model under constant current.',
            })}
          />
          <figcaption>
            {t('home.hh.caption', {
              defaultValue: 'A single neuron. The squid-axon equations, stepped on this page: {{n}} spikes in 40 ms.',
              n: hh.spikes.length,
            })}{' '}
            <Link
              to="/adaptive-intelligence/models/$model"
              params={{ model: 'hodgkin-huxley' }}
              className="ai-textlink"
            >
              {t('home.hh.link', { defaultValue: 'The datasheet' })}
            </Link>
          </figcaption>
        </figure>
        <figure data-rise="">
          {raster ? (
            <RasterPlot raster={raster} />
          ) : (
            <div className="ai-raster-wait" role="status">
              {t('home.raster.wait', { defaultValue: 'Running 1,000 neurons for 300 ms.' })}
            </div>
          )}
          <figcaption>
            {t('home.raster.caption', {
              defaultValue:
                'A small network. 1,000 leaky integrate-and-fire neurons, the last 200 ms of a seeded run, every third neuron drawn.',
            })}{' '}
            <Link
              to="/adaptive-intelligence/simulations/$simulation"
              params={{ simulation: 'brunel-2000' }}
              className="ai-textlink"
            >
              {t('home.raster.link', { defaultValue: 'The study' })}
            </Link>
          </figcaption>
        </figure>
      </div>
    </section>
  );
}

/* ── the Emulator, as four steps ─────────────────────────────────────────── */

function Loop() {
  const { t } = useTranslation('c-rmhtech');
  const steps = [
    {
      id: 'propose',
      title: t('home.loop.propose', { defaultValue: 'Propose' }),
      body: t('home.loop.propose.body', {
        defaultValue:
          'From a question, it picks a model, the parameters to vary and the statistics that would count as an answer.',
      }),
    },
    {
      id: 'size',
      title: t('home.loop.budget', { defaultValue: 'Size' }),
      body: t('home.loop.budget.body', {
        defaultValue:
          'It chooses an integrator and a time step, then prices the run in memory, FLOP and communication before spending any.',
      }),
    },
    {
      id: 'run',
      title: t('home.loop.run', { defaultValue: 'Run' }),
      body: t('home.loop.run.body', {
        defaultValue: 'It executes with a fixed seed on named hardware and writes spikes and state as it goes.',
      }),
    },
    {
      id: 'validate',
      title: t('home.loop.validate', { defaultValue: 'Validate' }),
      body: t('home.loop.validate.body', {
        defaultValue:
          'It re-runs at a finer step and a second seed, compares statistics with the reference and reports the distance.',
      }),
    },
  ];
  return (
    <section className="ai-loop" aria-labelledby="loop-h">
      <h2 id="loop-h" className="ai-h2" data-rise="">
        {t('home.loop.title', { defaultValue: 'The Emulator: a simulation co-scientist' })}
      </h2>
      <p className="ai-body" data-rise="">
        {t('home.loop.lede', {
          defaultValue:
            'It does the bookkeeping that makes a simulation worth believing, and it logs every run to the Ledger. It does not decide what a result means.',
        })}
      </p>
      <ol className="ai-steps">
        {steps.map((s, i) => (
          <li key={s.id} className="ai-step" data-rise="">
            <span className="ai-step-no" aria-hidden="true">
              {i + 1}
            </span>
            <h3 className="ai-step-name">{s.title}</h3>
            <p>{s.body}</p>
          </li>
        ))}
      </ol>
      <p data-rise="">
        <Link to="/adaptive-intelligence/emulator" className="ai-textlink">
          {t('home.loop.more', { defaultValue: 'Follow one run end to end' })}
        </Link>
      </p>
    </section>
  );
}

/** FNV-1a, 32 bits: a real checksum of the visible text, standing in for the SHA-256 the Ledger itself stores. */
function fnv1a(text: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, '0');
}

function LedgerLine() {
  const { t } = useTranslation('c-rmhtech');
  const entry = 'run brunel-2000 | model lif-1 | seed 2000 | dt 0.1 ms | integrator exp-euler | hardware cpu-1';
  return (
    <section className="ai-ledger" aria-labelledby="lt-h" data-rise="">
      <h2 id="lt-h" className="ai-h2">
        {t('home.ledger.title-2', { defaultValue: 'Every run, one line' })}
      </h2>
      <p className="ai-body">
        {t('home.ledger.lede-2', {
          defaultValue:
            'Model version, parameters, seed, integrator, hardware and the hash of every output. The checksum at the end of this line is computed from the line above it, here, in your browser.',
        })}
      </p>
      <p className="ai-typed">
        <span>{entry}</span>
        <span className="ai-typed-sum">{` | fnv1a ${fnv1a(entry)}`}</span>
      </p>
      <p>
        <Link to="/adaptive-intelligence/ledger" className="ai-textlink">
          {t('home.ledger.link', { defaultValue: 'Open the Ledger' })}
        </Link>
      </p>
    </section>
  );
}

function Studies() {
  const { t } = useTranslation('c-rmhtech');
  const sims = useSimulations();
  return (
    <section className="ai-studies" aria-labelledby="teaser-h">
      <h2 id="teaser-h" className="ai-h2" data-rise="">
        {t('home.sims.title', { defaultValue: 'Simulations you can check' })}
      </h2>
      <p className="ai-body" data-rise="">
        {t('home.sims.lede', {
          defaultValue:
            'Five studies on published models, each with its parameters, the numbers it rests on and the ways it can be wrong.',
        })}
      </p>
      <ol className="ai-study-list">
        {sims.map((c) => (
          <li key={c.id} data-rise="">
            <Link
              to="/adaptive-intelligence/simulations/$simulation"
              params={{ simulation: c.id }}
              className="ai-study"
            >
              <span className="ai-study-field">{c.field}</span>
              <span className="ai-study-title">{c.title}</span>
              <span className="ai-study-go" aria-hidden="true">
                →
              </span>
            </Link>
          </li>
        ))}
      </ol>
    </section>
  );
}

function Close() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="ai-close" data-rise="">
      <p className="ai-close-line">
        {t('home.close.line', {
          defaultValue: 'A brain on a computer is a claim. A Ledger entry is how it gets checked.',
        })}
      </p>
      <p className="ai-body">
        {t('home.close.body', {
          defaultValue:
            'Request early access to the Emulator, or write to us about the simulation you would run first.',
        })}
      </p>
      <p className="ai-hero-links">
        <Link to="/adaptive-intelligence/contact" className="ai-btn">
          {t('request-access', { defaultValue: 'Request access' })}
        </Link>
        <Link to="/adaptive-intelligence/open-problems" className="ai-textlink">
          {t('home.close.open', { defaultValue: 'What is still unknown' })}
        </Link>
      </p>
    </section>
  );
}

/* ── the page ────────────────────────────────────────────────────────────── */

export default function HomePage() {
  const ref = useRef<HTMLDivElement>(null);
  const still = useStill();

  useReveal(ref);

  // The ruler marker and both odometers follow the rung heads as they pass 45% of the viewport height.
  useEffect(() => {
    const root = ref.current;
    if (!root) return;
    const odos = Array.from(root.querySelectorAll<HTMLElement>('.ai-odo'));
    const marker = root.querySelector<HTMLElement>('.ai-ruler-marker');
    const heads = Array.from(root.querySelectorAll<HTMLElement>('.ai-rung-name'));
    const write = (logv: number) => {
      const v = Math.round(10 ** logv);
      for (const o of odos) setOdometer(o, v);
      if (marker) marker.style.setProperty('--f', String(logv / ODO_WHEELS));
    };
    if (still) {
      write(Math.log10(HUMAN));
      return;
    }
    let raf = 0;
    const update = () => {
      raf = 0;
      const line = window.innerHeight * 0.45;
      const ys = heads.map((h) => h.getBoundingClientRect().top + 10);
      let logv = LOGS[0]!;
      if (line >= ys[ys.length - 1]!) logv = LOGS[LOGS.length - 1]!;
      else if (line > ys[0]!) {
        let i = 0;
        while (i < ys.length - 2 && line >= ys[i + 1]!) i++;
        const t = smooth(0.2, 0.8, (line - ys[i]!) / (ys[i + 1]! - ys[i]!));
        logv = LOGS[i]! + (LOGS[i + 1]! - LOGS[i]!) * t;
      }
      write(logv);
    };
    const onScroll = () => {
      if (!raf) raf = requestAnimationFrame(update);
    };
    update();
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onScroll);
    return () => {
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onScroll);
      if (raf) cancelAnimationFrame(raf);
    };
  }, [still]);

  return (
    <>
      <Memorial />
      <AiPage id="index" ground="paper">
        <div ref={ref} className="ai-idx" data-still={still ? '' : undefined}>
          <Ruler />
          <div className="ai-idx-main">
            <Hero />
            <Ladder />
            <Constants />
            <LiveFigures />
            <Loop />
            <LedgerLine />
            <Studies />
            <Close />
          </div>
        </div>
      </AiPage>
      <KeynoteHall />
    </>
  );
}
