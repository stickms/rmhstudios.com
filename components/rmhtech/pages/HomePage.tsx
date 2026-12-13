/**
 * Adaptive Intelligence: the index, composed from the page kit (kit.tsx) as a product page in the keynote scheme. It opens
 * in memory of Steve Jobs (keynote/Memorial), then the lab's launch line over Cajal's plate of two Purkinje cells, the two
 * simulators (the fly brain and the brain lab) and the models in four tiles, then the ladder: seven rungs from one neuron to a human brain on the stage, beside one large odometer that counts the
 * neurons in view as the reader scrolls (compute per rung from lib/adaptive-intelligence/compute.ts, assumptions shown).
 * Two live figures in stage tiles, the Emulator's four steps, one Ledger line with a real checksum, the studies as ruled
 * rows, and the close; it ends on the keynote hall (keynote/KeynoteHall).
 *
 * Still path (reduced motion, or the Still motion setting): the odometer reads the human figure at rest, nothing is armed,
 * nothing drifts, every Fill is ink.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { RUNGS, formatSi, rungEstimate } from '@/lib/adaptive-intelligence/compute';
import { BRUNEL_MINI, brunelRaster, hhRun } from '@/lib/adaptive-intelligence/neuro';
import type { Raster } from '@/lib/adaptive-intelligence/neuro';
import { clamp01 } from '@/lib/core/math';
import { AiPage } from '../Shell';
import { Band, Chevron, Cta, Fill, Hero, Oversize, RowInner, Rows, SectionHead, Tile, Tiles } from '../kit';
import { Odometer, setOdometer } from '../Odometer';
import { Plot } from '../plot';
import { useStill } from '../motion/prefers';
import { useRungText } from '../rungs';
import { useSimulations } from '../simulations';
import { Memorial } from '../keynote/Memorial';
import { KeynoteHall } from '../keynote/KeynoteHall';
import './home.css';

const SORTED = [...RUNGS].sort((a, b) => a.neurons - b.neurons);
const LOGS = SORTED.map((r) => Math.log10(r.neurons));
const HUMAN = SORTED[SORTED.length - 1]!.neurons;
const smooth = (a: number, b: number, x: number) => {
  const t = clamp01((x - a) / (b - a));
  return t * t * (3 - 2 * t);
};

/* ── first screen ────────────────────────────────────────────────────────── */

function Opening() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <Band ground="paper" width="wide" className="ai-home-open" labelledBy="ai-h1">
      <Hero
        eyebrow={t('home.eyebrow', { defaultValue: 'A brain-simulation lab' })}
        title={t('home.hero-heading-count', { defaultValue: 'Eighty-six billion neurons.' })}
        turn={t('home.hero-we-one', { defaultValue: 'We start with one.' })}
        lede={t('home.hero-sub', {
          defaultValue:
            'One brain, simulated one spike at a time. We build software that runs nervous systems on computers, and an Emulator that proposes, runs and validates the simulations, with every run recorded so anyone can repeat it.',
        })}
        actions={
          <>
            <Link to="/adaptive-intelligence/fly" className="ai-btn">
              {t('home.try-fly', { defaultValue: 'Try the fly' })}
            </Link>
            <Link to="/adaptive-intelligence/lab" className="ai-btn ai-btn--ghost">
              {t('home.open-lab', { defaultValue: 'Open the lab' })}
            </Link>
          </>
        }
        media={
          <figure className="ai-home-plate">
            <div className="ai-home-plate-frame">
              <img
                src="/images/adaptive-intelligence/cajal-purkinje.webp"
                alt={t('home.plate.alt', {
                  defaultValue:
                    'Cajal’s ink drawing of two Purkinje cells, each a dark cell body with a dense fan of branches above it, among small granule cells.',
                })}
                width={437}
                height={694}
                fetchPriority="high"
                decoding="async"
              />
            </div>
            <figcaption className="ai-caption">
              {t('home.plate.caption-2', {
                defaultValue:
                  'Purkinje cells (A) and granule cells (B) of the pigeon cerebellum. Santiago Ramón y Cajal, 1899. Instituto Cajal, Madrid. Public domain.',
              })}
            </figcaption>
          </figure>
        }
      />
    </Band>
  );
}

/* ── the simulators and the models, one tap from the first screen ────────── */

function Featured() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <Band ground="paper" width="wide" className="ai-home-featured" labelledBy="feat-h" tight>
      <SectionHead
        id="feat-h"
        align="center"
        eyebrow={t('home.feat.eyebrow', { defaultValue: 'Run it yourself' })}
        title={t('home.feat.title', { defaultValue: 'Brains you can run in a browser' })}
      />
      <Tiles>
        <Tile
          span={7}
          tone="stage"
          eyebrow={t('home.feat.fly.eyebrow', { defaultValue: 'Fly brain' })}
          title={t('home.feat.fly.title', { defaultValue: 'A whole fly brain, wired from the connectome' })}
          body={
            <p>
              {t('home.feat.fly.body', {
                defaultValue:
                  'The FlyWire wiring diagram of an adult fruit fly, run as a spiking network on your device. Taste sugar, touch an antenna or loom a shadow, and watch the fly answer as it walks its arena.',
              })}
            </p>
          }
          more={
            <Link to="/adaptive-intelligence/fly" className="ai-more">
              {t('home.try-fly', { defaultValue: 'Try the fly' })}
              <Chevron />
            </Link>
          }
        />
        <Tile
          span={5}
          tone="accent"
          eyebrow={t('home.feat.lab.eyebrow', { defaultValue: 'Brain lab' })}
          title={t('home.feat.lab.title', { defaultValue: 'Compose a brain. Let it evolve.' })}
          body={
            <p>
              {t('home.feat.lab.body', {
                defaultValue:
                  'Build networks from spiking populations, add noise and plasticity, then let a population of nervous systems evolve under selection, from a nerve net upward.',
              })}
            </p>
          }
          more={
            <Link to="/adaptive-intelligence/lab" className="ai-more">
              {t('home.open-lab', { defaultValue: 'Open the lab' })}
              <Chevron />
            </Link>
          }
        />
        <Tile
          span={6}
          eyebrow={t('home.feat.models.eyebrow', { defaultValue: 'Models' })}
          title={t('home.feat.models.title', { defaultValue: 'Every model, as a datasheet' })}
          body={
            <p>
              {t('home.feat.models.body', {
                defaultValue:
                  'Each neuron and network model with its equations, its parameters and the papers it comes from.',
              })}
            </p>
          }
          more={
            <Link to="/adaptive-intelligence/models" className="ai-more">
              {t('home.feat.models.link', { defaultValue: 'See the models' })}
              <Chevron />
            </Link>
          }
        />
        <Tile
          span={6}
          eyebrow={t('home.feat.sims.eyebrow', { defaultValue: 'Simulations' })}
          title={t('home.feat.sims.title', { defaultValue: 'Published studies, re-run' })}
          body={
            <p>
              {t('home.feat.sims.body', {
                defaultValue:
                  'Landmark network studies rebuilt and run again, with the settings and the result side by side.',
              })}
            </p>
          }
          more={
            <Link to="/adaptive-intelligence/simulations" className="ai-more">
              {t('home.feat.sims.link', { defaultValue: 'See the studies' })}
              <Chevron />
            </Link>
          }
        />
      </Tiles>
    </Band>
  );
}

/* ── the ladder: seven rungs beside one count ────────────────────────────── */

function Ladder() {
  const { t } = useTranslation('c-rmhtech');
  const lf = useLocaleFormat();
  const text = useRungText();
  return (
    <Band ground="screen" width="wide" className="ai-home-ladder" labelledBy="ladder-h">
      <SectionHead
        id="ladder-h"
        eyebrow={t('home.ladder.eyebrow', { defaultValue: 'The ladder' })}
        title={t('home.ladder.title-2', { defaultValue: 'Eleven orders of magnitude, seven stops' })}
        lede={t('home.ladder.lede-short', {
          defaultValue: 'From one cell to a human brain, with the memory and compute each would take to run in real time.',
        })}
      />
      <div className="ai-ladder">
        <div className="ai-ladder-count">
          <div className="ai-ladder-count-in">
            <Odometer className="ai-odo--big" />
            <p className="ai-ladder-unit">
              <span className="ai-live-only">{t('home.count.label', { defaultValue: 'neurons in view' })}</span>
              <span className="ai-still-only">
                {t('home.count.still-2', { defaultValue: 'neurons in a human brain' })}
              </span>
            </p>
            <span className="ai-sr">
              {t('home.count.sr', {
                defaultValue: 'The count runs from 1 neuron to 86 billion as you read down the page.',
              })}
            </span>
          </div>
        </div>
        <ol className="ai-rungs">
          {SORTED.map((r) => {
            const e = rungEstimate(r);
            const k = Math.round(Math.log10(r.neurons));
            return (
              <li key={r.id} className="ai-rung" data-rung={r.id} data-rise="">
                <p className="ai-rung-scale">
                  10<sup>{k}</sup>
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
      </div>
    </Band>
  );
}

function Constants() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <Band ground="paper" width="text" className="ai-home-constants" labelledBy="const-h">
      <SectionHead
        id="const-h"
        eyebrow={t('home.constants.eyebrow', { defaultValue: 'The arithmetic' })}
        title={t('home.constants.title', { defaultValue: 'One formula, stated constants' })}
      />
      <Fill>
        {t('home.ladder.lede', {
          defaultValue:
            'Memory and compute above come from one formula with stated constants: 10 FLOP per neuron update at 0.1 ms, 10 FLOP and 8 bytes per synapse, 64 bytes per neuron. It is a count, not a benchmark, and it prices a point-neuron model. The human figure is what that model would cost, not what a brain needs.',
        })}
      </Fill>
      <p className="ai-home-more" data-rise="">
        <Link to="/adaptive-intelligence/compute" className="ai-more">
          {t('home.ladder.link', { defaultValue: 'Change the constants in the calculator' })}
          <Chevron />
        </Link>
      </p>
    </Band>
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
      // inhibitory cells (the last fifth) are the second pen, with a longer tick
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
          {t('home.raster.key-2', { defaultValue: 'excitatory · inhibitory (long ticks)' })}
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
    <Band ground="paper" width="wide" className="ai-home-live" labelledBy="live-h" tight>
      <SectionHead
        id="live-h"
        align="center"
        eyebrow={t('home.live.eyebrow', { defaultValue: 'Running on this page' })}
        title={t('home.live.title', { defaultValue: 'From one equation to a thousand cells' })}
      />
      <Tiles>
        <Tile
          span={6}
          tone="stage"
          eyebrow={t('home.hh.eyebrow', { defaultValue: 'One neuron' })}
          title={t('home.hh.title', { defaultValue: 'Hodgkin and Huxley, 1952' })}
          body={
            <p>
              {t('home.hh.caption', {
                defaultValue: 'A single neuron. The squid-axon equations, stepped on this page: {{n}} spikes in 40 ms.',
                n: hh.spikes.length,
              })}
            </p>
          }
          more={
            <Link
              to="/adaptive-intelligence/models/$model"
              params={{ model: 'hodgkin-huxley' }}
              className="ai-more"
            >
              {t('home.hh.link', { defaultValue: 'The datasheet' })}
              <Chevron />
            </Link>
          }
          media={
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
          }
        />
        <Tile
          span={6}
          tone="stage"
          eyebrow={t('home.raster.eyebrow', { defaultValue: 'A thousand neurons' })}
          title={t('home.raster.title', { defaultValue: 'Brunel’s network, 2000' })}
          body={
            <p>
              {t('home.raster.caption', {
                defaultValue:
                  'A small network. 1,000 leaky integrate-and-fire neurons, the last 200 ms of a seeded run, every third neuron drawn.',
              })}
            </p>
          }
          more={
            <Link
              to="/adaptive-intelligence/simulations/$simulation"
              params={{ simulation: 'brunel-2000' }}
              className="ai-more"
            >
              {t('home.raster.link', { defaultValue: 'The study' })}
              <Chevron />
            </Link>
          }
          media={
            raster ? (
              <RasterPlot raster={raster} />
            ) : (
              <div className="ai-raster-wait" role="status">
                {t('home.raster.wait', { defaultValue: 'Running 1,000 neurons for 300 ms.' })}
              </div>
            )
          }
        />
      </Tiles>
    </Band>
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
    <Band ground="sheet" width="wide" className="ai-home-loop" labelledBy="loop-h">
      <SectionHead
        id="loop-h"
        eyebrow={t('home.loop.eyebrow', { defaultValue: 'The Emulator' })}
        title={t('home.loop.title-2', { defaultValue: 'A simulation co-scientist.' })}
        turn={t('home.loop.turn', { defaultValue: 'Four steps, every run.' })}
        lede={t('home.loop.lede', {
          defaultValue:
            'It does the bookkeeping that makes a simulation worth believing, and it logs every run to the Ledger. It does not decide what a result means.',
        })}
      >
        <Link to="/adaptive-intelligence/emulator" className="ai-more">
          {t('home.loop.more', { defaultValue: 'Follow one run end to end' })}
          <Chevron />
        </Link>
      </SectionHead>
      <ol className="ai-tiles ai-home-steps">
        {steps.map((s, i) => (
          <Tile
            key={s.id}
            as="li"
            span={3}
            eyebrow={<span className="ai-home-step-n">{String(i + 1).padStart(2, '0')}</span>}
            title={s.title}
            body={<p>{s.body}</p>}
          />
        ))}
      </ol>
    </Band>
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
    <Band ground="screen" width="base" className="ai-home-ledger" labelledBy="lt-h">
      <SectionHead
        id="lt-h"
        align="center"
        eyebrow={t('home.ledger.eyebrow', { defaultValue: 'The Ledger' })}
        title={t('home.ledger.title-2', { defaultValue: 'Every run, one line' })}
        lede={t('home.ledger.lede-2', {
          defaultValue:
            'Model version, parameters, seed, integrator, hardware and the hash of every output. The checksum at the end of this line is computed from the line above it, here, in your browser.',
        })}
      />
      <p className="ai-home-line" data-rise="" dir="ltr">
        <span>{entry}</span>
        <span className="ai-home-line-sum">{` | fnv1a ${fnv1a(entry)}`}</span>
      </p>
      <p className="ai-home-more ai-home-more--center" data-rise="">
        <Link to="/adaptive-intelligence/ledger" className="ai-more">
          {t('home.ledger.link', { defaultValue: 'Open the Ledger' })}
          <Chevron />
        </Link>
      </p>
    </Band>
  );
}

function Studies() {
  const { t } = useTranslation('c-rmhtech');
  const sims = useSimulations();
  return (
    <Band ground="paper" width="wide" className="ai-home-studies" labelledBy="teaser-h">
      <SectionHead
        id="teaser-h"
        eyebrow={t('home.sims.eyebrow', { defaultValue: 'Studies' })}
        title={t('home.sims.title', { defaultValue: 'Simulations you can check' })}
        lede={t('home.sims.lede', {
          defaultValue:
            'Five studies on published models, each with its parameters, the numbers it rests on and the ways it can be wrong.',
        })}
      />
      <Rows>
        {sims.map((c) => (
          <li key={c.id} data-rise="">
            <Link
              to="/adaptive-intelligence/simulations/$simulation"
              params={{ simulation: c.id }}
              className="ai-row"
            >
              <RowInner title={c.title} meta={c.field} />
            </Link>
          </li>
        ))}
      </Rows>
    </Band>
  );
}

function Close() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <>
      <Band ground="paper" width="full" className="ai-home-over" tight>
        <Oversize>{t('home.over', { defaultValue: 'One spike at a time.' })}</Oversize>
      </Band>
      <Band ground="sheet" width="base" className="ai-home-close" labelledBy="close-h">
        <Cta
          id="close-h"
          title={t('home.close.claim', { defaultValue: 'A brain on a computer is a claim.' })}
          turn={t('home.close.check', { defaultValue: 'A Ledger entry is how it gets checked.' })}
          body={t('home.close.body', {
            defaultValue:
              'Request early access to the Emulator, or write to us about the simulation you would run first.',
          })}
          actions={
            <>
              <Link to="/adaptive-intelligence/contact" className="ai-btn">
                {t('request-access', { defaultValue: 'Request access' })}
              </Link>
              <Link to="/adaptive-intelligence/open-problems" className="ai-btn ai-btn--ghost">
                {t('home.close.open-2', { defaultValue: 'Open problems' })}
              </Link>
            </>
          }
        />
      </Band>
    </>
  );
}

/* ── the page ────────────────────────────────────────────────────────────── */

export default function HomePage() {
  const ref = useRef<HTMLDivElement>(null);
  const still = useStill();

  // The odometer follows the rung names as they pass 45% of the viewport height; a scroll handler coalesced to one
  // frame, writing eleven transforms, and nothing while the page is still.
  useEffect(() => {
    const root = ref.current;
    if (!root) return;
    const odo = root.querySelector<HTMLElement>('.ai-odo');
    const heads = Array.from(root.querySelectorAll<HTMLElement>('.ai-rung-name'));
    if (!odo) return;
    const write = (logv: number) => setOdometer(odo, Math.round(10 ** logv));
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
        <div ref={ref} className="ai-home" data-still={still ? '' : undefined}>
          <Opening />
          <Featured />
          <Ladder />
          <Constants />
          <LiveFigures />
          <Loop />
          <LedgerLine />
          <Studies />
          <Close />
        </div>
      </AiPage>
      <KeynoteHall />
    </>
  );
}
