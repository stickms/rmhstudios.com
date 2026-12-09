/**
 * Neuromorphic hardware: three published chips drawn at floorplan scale, one core per cell, with the papers' counts
 * beside each. On a wide screen the page is a pinned horizontal strip: the vertical scroll carries the strip along a
 * phosphor event bus (panel 1 "why a different machine", the three chips, then what changes in a port and what to
 * measure). On a phone, or when stillness is wanted, it is an ordinary vertical page with every grid already lit.
 * No energy numbers are stated: they depend on activity and are not ours to claim.
 */
import { useEffect, useId, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { SpikeRule } from '../SpikeRule';
import { RefList } from '../Refs';
import { PIN_QUERY, useStill } from '../motion/prefers';
import { formatNumber } from '@/lib/core/format';
import { mulberry32 } from '@/lib/core/rng';
import './neuromorphic.css';

/** The papers' own counts. Everything shown per core or per neuron below is computed from these. */
const TRUENORTH = { cores: 4096, neurons: 1_000_000, synapses: 256_000_000, grid: [64, 64] as const };
const LOIHI = { cores: 128, neurons: 130_000, synapses: 130_000_000, grid: [16, 8] as const };
const SPINNAKER = { cores: 1_000_000, side: 1000 };

// Counts are set in Western digits on every locale, so the server and the client print the same text.
const fmt = (n: number) => formatNumber(n, 'en');

function CellGrid({ cols, rows, mark }: { cols: number; rows: number; mark?: readonly [number, number] }) {
  const id = useId();
  return (
    <svg
      className="nm-plan"
      viewBox={`0 0 ${cols} ${rows}`}
      role="img"
      aria-hidden="true"
      focusable="false"
      preserveAspectRatio="xMidYMid meet"
    >
      <defs>
        <pattern id={id} width="1" height="1" patternUnits="userSpaceOnUse">
          <rect x="0.09" y="0.09" width="0.82" height="0.82" />
        </pattern>
      </defs>
      <rect className="nm-cells" width={cols} height={rows} fill={`url(#${id})`} />
      {mark ? (
        <g className="nm-mark">
          <rect x={mark[0] - 0.3} y={mark[1] - 0.3} width="1.6" height="1.6" />
        </g>
      ) : null}
    </svg>
  );
}

/** One TrueNorth core opened up: 256 axons in, a crossbar of synapse memory, 256 neurons out, and the router. */
function CoreSchematic({
  labels,
}: {
  labels: { axons: string; neurons: string; memory: string; memoryName: string; memorySize: string; router: string };
}) {
  const id = useId();
  return (
    <svg className="nm-core" viewBox="0 0 220 200" role="img" aria-label={labels.memory} focusable="false">
      <defs>
        <pattern id={id} width="8" height="8" patternUnits="userSpaceOnUse">
          <circle cx="4" cy="4" r="1.2" />
        </pattern>
      </defs>
      <rect className="nm-core-xbar" x="40" y="30" width="144" height="112" />
      <rect x="40" y="30" width="144" height="112" fill={`url(#${id})`} className="nm-core-dots" />
      {Array.from({ length: 7 }, (_, k) => (
        <path key={`a${k}`} className="nm-core-wire" d={`M16 ${42 + k * 16}H40`} />
      ))}
      {Array.from({ length: 9 }, (_, k) => (
        <path key={`n${k}`} className="nm-core-wire" d={`M${52 + k * 16} 142v16`} />
      ))}
      <rect className="nm-core-router" x="40" y="160" width="144" height="26" />
      <text x="2" y="22" className="nm-core-t">
        {labels.axons}
      </text>
      <text x="40" y="177" dx="8" className="nm-core-t nm-core-t--in">
        {labels.router}
      </text>
      {/* Two short lines inside the crossbar, each on a screen-coloured stroke so the dots never print through. */}
      <text x="48" y="116" className="nm-core-t nm-core-t--v" aria-hidden="true">
        {labels.memoryName}
      </text>
      <text x="48" y="132" className="nm-core-t nm-core-t--v" aria-hidden="true">
        {labels.memorySize}
      </text>
      <text x="218" y="22" textAnchor="end" className="nm-core-t">
        {labels.neurons}
      </text>
    </svg>
  );
}

/** A million cores, one pixel each, drawn once. Cores that are "awake" in this snapshot are brighter. */
function SpinnakerField() {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    const ctx = c?.getContext('2d');
    if (!c || !ctx) return;
    const n = SPINNAKER.side;
    const img = ctx.createImageData(n, n);
    const rand = mulberry32(20141);
    for (let y = 0; y < n; y++) {
      for (let x = 0; x < n; x++) {
        const o = (y * n + x) * 4;
        // faint board lines every 100 cores, phosphor cores (#7be3b0, the site's pen 1 on screen) with a seeded brightness
        const board = x % 100 === 0 || y % 100 === 0;
        const v = board ? 0.55 : 0.22 + rand() * 0.55 * (rand() < 0.18 ? 1 : 0.35);
        img.data[o] = 123 * v;
        img.data[o + 1] = 227 * v;
        img.data[o + 2] = 176 * v;
        img.data[o + 3] = 255;
      }
    }
    ctx.putImageData(img, 0, 0);
  }, []);
  return (
    <canvas
      ref={ref}
      className="nm-field nm-cells"
      width={SPINNAKER.side}
      height={SPINNAKER.side}
      aria-hidden="true"
    />
  );
}

function Panel({
  id,
  className = '',
  children,
  labelledBy,
}: {
  id: string;
  className?: string;
  children: ReactNode;
  labelledBy: string;
}) {
  return (
    <section id={id} className={`nm-panel ${className}`} data-panel="" aria-labelledby={labelledBy}>
      {children}
    </section>
  );
}

export default function NeuromorphicPage() {
  const { t } = useTranslation('c-rmhtech');
  const root = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const strip = useRef<HTMLDivElement>(null);
  const [wide, setWide] = useState(false);
  const still = useStill();
  const pinned = wide && !still;

  // Pin on a wide, tall screen when motion is allowed; otherwise the page is plain and vertical.
  useEffect(() => {
    const mq = window.matchMedia(PIN_QUERY);
    const sync = () => setWide(mq.matches);
    sync();
    mq.addEventListener('change', sync);
    return () => mq.removeEventListener('change', sync);
  }, []);

  // Vertical scroll carries the strip sideways. One rAF per scroll event, nothing running at rest.
  useEffect(() => {
    const tr = track.current;
    const st = stage.current;
    const sp = strip.current;
    if (!pinned || !tr || !st || !sp) return;
    const rtl = getComputedStyle(tr).direction === 'rtl';
    const bar = () => parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--ai-bar-h')) || 56;
    let travel = 0;
    let frame = 0;
    const measure = () => {
      travel = Math.max(0, sp.scrollWidth - st.clientWidth);
      tr.style.blockSize = `${travel + st.clientHeight}px`;
    };
    const progress = () => {
      const top = tr.getBoundingClientRect().top;
      return travel > 0 ? Math.min(1, Math.max(0, (bar() - top) / travel)) : 0;
    };
    const paint = () => {
      frame = 0;
      const p = progress();
      sp.style.transform = `translate3d(${(rtl ? 1 : -1) * p * travel}px,0,0)`;
      st.style.setProperty('--nm-p', p.toFixed(4));
    };
    const queue = () => {
      if (!frame) frame = requestAnimationFrame(paint);
    };
    measure();
    paint();
    window.addEventListener('scroll', queue, { passive: true });
    const ro = new ResizeObserver(() => {
      measure();
      queue();
    });
    ro.observe(sp);
    ro.observe(st);
    // Keyboard focus inside an off-screen panel brings that panel into view by scrolling the page.
    const onFocusIn = (e: FocusEvent) => {
      const panel = (e.target as HTMLElement).closest<HTMLElement>('[data-panel]');
      if (!panel) return;
      const s = st.getBoundingClientRect();
      const r = panel.getBoundingClientRect();
      const delta = rtl ? s.right - r.right : r.left - s.left;
      if (Math.abs(delta) < 2 && r.width <= s.width) return;
      const wanted = Math.min(travel, Math.max(0, progress() * travel + delta));
      const trackTop = window.scrollY + tr.getBoundingClientRect().top;
      window.scrollTo({ top: trackTop - bar() + wanted });
    };
    sp.addEventListener('focusin', onFocusIn);
    return () => {
      window.removeEventListener('scroll', queue);
      sp.removeEventListener('focusin', onFocusIn);
      ro.disconnect();
      if (frame) cancelAnimationFrame(frame);
      tr.style.blockSize = '';
      sp.style.transform = '';
    };
  }, [pinned]);

  // The grids power on once, in four steps, as their panel arrives. Armed only when motion is allowed.
  useEffect(() => {
    const el = root.current;
    if (!el || still || typeof IntersectionObserver === 'undefined') return;
    const cells = Array.from(el.querySelectorAll<HTMLElement>('.nm-cells'));
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (!e.isIntersecting) continue;
          e.target.classList.add('is-on');
          io.unobserve(e.target);
        }
      },
      { threshold: 0.25 },
    );
    for (const c of cells) {
      c.classList.add('is-armed');
      io.observe(c);
    }
    return () => {
      io.disconnect();
      for (const c of cells) c.classList.remove('is-armed', 'is-on');
    };
  }, [still]);

  const perNeuronTN = Math.round(TRUENORTH.synapses / TRUENORTH.neurons);
  const perNeuronLo = Math.round(LOIHI.synapses / LOIHI.neurons);
  const perCoreTN = Math.round(TRUENORTH.neurons / TRUENORTH.cores);
  const perCoreLo = Math.round(LOIHI.neurons / LOIHI.cores);

  const row = (k: string, v: string) => (
    <div className="nm-fact" key={k}>
      <dt>{k}</dt>
      <dd>{v}</dd>
    </div>
  );
  const kCores = t('nm.f.cores', { defaultValue: 'Cores' });
  const kNeurons = t('nm.f.neurons', { defaultValue: 'Neurons' });
  const kSynapses = t('nm.f.synapses', { defaultValue: 'Synapses' });
  const kPerCore = t('nm.f.percore', { defaultValue: 'Neurons per core' });
  const kPerNeuron = t('nm.f.perneuron', { defaultValue: 'Synapses per neuron' });
  const kTarget = t('nm.f.target', { defaultValue: 'Target machine' });

  const port = [
    t('nm.port.1', {
      defaultValue: 'Weights are rounded to a few bits, so a network tuned in floating point may need retuning.',
    }),
    t('nm.port.2', {
      defaultValue:
        'The neuron model is fixed or only partly configurable, so a model may need refitting to the chip’s equations.',
    }),
    t('nm.port.3', {
      defaultValue:
        'Each core holds limited neurons and fan-in, so the network is partitioned and the partition decides the spike traffic.',
    }),
    t('nm.port.4', { defaultValue: 'Time advances in the chip’s own steps, so delays are rounded to them.' }),
  ];
  const measure = [
    t('nm.measure.1', {
      defaultValue: 'Statistics against the float reference at the chip’s step: rates, irregularity, correlations.',
    }),
    t('nm.measure.2', {
      defaultValue: 'Energy per synaptic event, only with the firing rate and spike traffic it was measured at.',
    }),
    t('nm.measure.3', { defaultValue: 'Throughput relative to real time, with the fraction of cores used.' }),
  ];

  return (
    <AiPage id="neuro" ground="screen" className="nm">
      <div ref={root} className="nm-root">
        <div ref={track} className={`nm-track${pinned ? ' is-pinned' : ''}`}>
          <div ref={stage} className="nm-stage" style={{ '--nm-p': 0 } as CSSProperties}>
            <div ref={strip} className="nm-strip">
              <Panel id="why" className="nm-p-why" labelledBy="nm-why-h">
                <p className="nm-kicker">{t('nm.hero.title', { defaultValue: 'Neuromorphic hardware' })}</p>
                <h1 className="nm-h1" id="nm-why-h">
                  {t('nm.why.title', { defaultValue: 'Why a different machine' })}
                </h1>
                <SpikeRule className="nm-spike" />
                <p className="nm-lede">
                  {t('nm.why.lede', {
                    defaultValue:
                      'A conventional processor spends most of a spiking simulation moving synaptic weights from memory. A neuromorphic chip stores the weight beside the neuron that uses it and does work only when a spike arrives. Activity in a brain-like network is sparse, so there is a lot of doing nothing to save.',
                  })}
                </p>
                <p className="nm-line">
                  {t('nm.hero.line', {
                    defaultValue:
                      'Chips built to run spiking networks directly: events instead of a global clock, memory beside the compute, and weights of a few bits. A different set of trade-offs, measured not assumed.',
                  })}
                </p>
                <p className="nm-hint" aria-hidden="true">
                  {t('nm.hint', { defaultValue: 'Three chips follow, one core per cell.' })}
                </p>
              </Panel>

              <Panel id="truenorth" className="nm-p-chip" labelledBy="nm-tn-h">
                <header className="nm-chip-head">
                  <h2 className="nm-chip" id="nm-tn-h">
                    TrueNorth
                  </h2>
                  <p className="nm-cite">Merolla et al. 2014</p>
                </header>
                <div className="nm-chip-body">
                  <figure className="nm-fig">
                    <CellGrid cols={TRUENORTH.grid[0]} rows={TRUENORTH.grid[1]} mark={[41, 22]} />
                    <figcaption>
                      {t('nm.fig.tn', {
                        defaultValue: '64 by 64 cells, one per core. The marked core is opened up beside it.',
                      })}
                    </figcaption>
                  </figure>
                  <CoreSchematic
                    labels={{
                      axons: t('nm.core.axons', { defaultValue: '256 axons in' }),
                      neurons: t('nm.core.neurons', { defaultValue: '256 neurons out' }),
                      memory: t('nm.core.memory', { defaultValue: 'synapse memory, 256 × 256' }),
                      memoryName: t('nm.core.memory-name', { defaultValue: 'synapse memory' }),
                      memorySize: t('nm.core.memory-size', { defaultValue: '256 × 256' }),
                      router: t('nm.core.router', { defaultValue: 'router' }),
                    }}
                  />
                  <div className="nm-chip-text">
                    <p>
                      {t('nm.truenorth', {
                        defaultValue:
                          'A digital chip of 4,096 cores holding one million spiking neurons and 256 million configurable synapses, with a fixed neuron model, event-driven.',
                      })}
                    </p>
                    <dl className="nm-facts">
                      {row(kCores, fmt(TRUENORTH.cores))}
                      {row(kNeurons, fmt(TRUENORTH.neurons))}
                      {row(kSynapses, fmt(TRUENORTH.synapses))}
                      {row(kPerCore, `≈ ${fmt(perCoreTN)}`)}
                      {row(kPerNeuron, fmt(perNeuronTN))}
                    </dl>
                  </div>
                </div>
              </Panel>

              <Panel id="loihi" className="nm-p-chip" labelledBy="nm-lo-h">
                <header className="nm-chip-head">
                  <h2 className="nm-chip" id="nm-lo-h">
                    Loihi
                  </h2>
                  <p className="nm-cite">Davies et al. 2018</p>
                </header>
                <div className="nm-chip-body nm-chip-body--wide">
                  <figure className="nm-fig nm-fig--wide">
                    <CellGrid cols={LOIHI.grid[0]} rows={LOIHI.grid[1]} />
                    <figcaption>
                      {t('nm.fig.lo', { defaultValue: '16 by 8 cells, one per core. Each core is far larger than a TrueNorth core.' })}
                    </figcaption>
                  </figure>
                  <div className="nm-chip-text">
                    <p>
                      {t('nm.loihi', {
                        defaultValue:
                          'A 128-core chip with about 130,000 neurons and 130 million synapses, with a configurable neuron model and on-chip learning rules.',
                      })}
                    </p>
                    <dl className="nm-facts">
                      {row(kCores, fmt(LOIHI.cores))}
                      {row(kNeurons, `≈ ${fmt(LOIHI.neurons)}`)}
                      {row(kSynapses, fmt(LOIHI.synapses))}
                      {row(kPerCore, `≈ ${fmt(perCoreLo)}`)}
                      {row(kPerNeuron, `≈ ${fmt(perNeuronLo)}`)}
                    </dl>
                  </div>
                </div>
              </Panel>

              <Panel id="spinnaker" className="nm-p-chip" labelledBy="nm-sp-h">
                <header className="nm-chip-head">
                  <h2 className="nm-chip" id="nm-sp-h">
                    SpiNNaker
                  </h2>
                  <p className="nm-cite">Furber et al. 2014</p>
                </header>
                <div className="nm-chip-body">
                  <figure className="nm-fig">
                    <SpinnakerField />
                    <figcaption>
                      {t('nm.fig.sp', {
                        defaultValue: 'One pixel per core, 1,000 by 1,000. Brighter cores are awake in this snapshot.',
                      })}
                    </figcaption>
                  </figure>
                  <div className="nm-chip-text">
                    <p>
                      {t('nm.spinnaker', {
                        defaultValue:
                          'A machine built from many small ARM cores that exchange spikes as tiny packets over a custom network, so neuron models stay programmable in software. The project’s target machine has a million cores.',
                      })}
                    </p>
                    <dl className="nm-facts">{row(kTarget, `${fmt(SPINNAKER.cores)} ${kCores.toLowerCase()}`)}</dl>
                  </div>
                </div>
              </Panel>

              <Panel id="port" className="nm-p-port" labelledBy="nm-port-h">
                <div className="nm-two">
                  <section>
                    <h2 className="nm-h2" id="nm-port-h">
                      {t('nm.port.title', { defaultValue: 'What changes in a port' })}
                    </h2>
                    <ol className="nm-list">
                      {port.map((p) => (
                        <li key={p}>{p}</li>
                      ))}
                    </ol>
                  </section>
                  <section aria-labelledby="nm-meas-h">
                    <h2 className="nm-h2" id="nm-meas-h">
                      {t('nm.measure.title', { defaultValue: 'What to measure' })}
                    </h2>
                    <ol className="nm-list">
                      {measure.map((p) => (
                        <li key={p}>{p}</li>
                      ))}
                    </ol>
                  </section>
                </div>
                <section aria-labelledby="nm-refs-h" className="nm-sources">
                  <h2 className="nm-h3" id="nm-refs-h">
                    {t('nm.refs.title', { defaultValue: 'Sources' })}
                  </h2>
                  <RefList ids={['furber-2014', 'merolla-2014', 'davies-2018']} className="nm-refs" />
                </section>
                <footer className="nm-foot">
                  <p className="nm-foot-line">
                    {t('nm.close.line', { defaultValue: 'Faster and cheaper only counts if it is still the same simulation.' })}
                  </p>
                  <p className="nm-foot-links">
                    <Link
                      to="/adaptive-intelligence/simulations/$simulation"
                      params={{ simulation: 'neuromorphic-port' }}
                      className="nm-link"
                    >
                      {t('nm.close.study', { defaultValue: 'The port study' })}
                    </Link>
                    <Link to="/adaptive-intelligence/compute" className="nm-link">
                      {t('nm.close.compute', { defaultValue: 'Price a network' })}
                    </Link>
                  </p>
                </footer>
              </Panel>
            </div>
            <div className="nm-bus" aria-hidden="true">
              <span className="nm-bus-event" />
            </div>
          </div>
        </div>
      </div>
    </AiPage>
  );
}
