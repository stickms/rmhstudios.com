/**
 * The Emulator, composed from the page kit (kit.tsx) as a product page in the keynote scheme. A launch line on paper,
 * then one run on the stage: a pill of six step links that follows the reader (Ask, Plan, Budget, Run, Check, Log), and
 * six numbered chapters, each with its typed record lines beside a figure computed on the page: the question as a point
 * in the (g, eta) plane, the 1.5 ms synaptic delay as fifteen steps of 0.1 ms, the budget as four logarithmic pens, the
 * spike raster with its population rate, a second seed laid over the first, and the run record itself. Then what the
 * Emulator does not decide, as three tiles, and the close.
 *
 * Still path: every figure is on the page already; the typed lines are complete and nothing animates.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Chapter, Chevron, Cta, Hero, SectionHead, Tile, Tiles } from '../kit';
import { Pow } from '../Pow';
import { BRUNEL_MINI, brunelRaster } from '@/lib/adaptive-intelligence/neuro';
import type { Raster } from '@/lib/adaptive-intelligence/neuro';
import { COMPUTE_DEFAULTS, estimateCompute, formatSi } from '@/lib/adaptive-intelligence/compute';
import './emulator.css';

const ORDER = ['ask', 'plan', 'budget', 'run', 'check', 'log'] as const;
type Stage = (typeof ORDER)[number];

/** The illustrative run record, one row per line written; `part` is the stage that writes it. Code, so not translated. */
const CARD: { k: string; v: string; part: Stage }[] = [
  { k: 'ask', v: 'regime of Brunel net, g=5, eta=2', part: 'ask' },
  { k: 'model', v: 'lif tau=20ms th=20mV', part: 'plan' },
  { k: 'int', v: 'expEuler dt=0.1ms delay=15', part: 'plan' },
  { k: 'seed', v: '2000', part: 'plan' },
  { k: 'cost', v: '78 M events/s · 0.13 GB', part: 'budget' },
  { k: 'hw', v: 'cpu x86_64 · 1 rank', part: 'budget' },
  { k: 'spikes', v: 'sha256:51d0…b9e', part: 'run' },
  { k: 'check', v: 'dt/2 · seed 2001 · rate, CV', part: 'check' },
  { k: 'id', v: 'H(parent ‖ body) = 7f3a…c21', part: 'log' },
];

function Typed({ part, extra }: { part: Stage; extra?: { k: string; v: string }[] }) {
  const rows = [...CARD.filter((r) => r.part === part), ...(extra ?? [])];
  return (
    <p className="em-typed" dir="ltr">
      {rows.map((r) => {
        const line = `${r.k.padEnd(7, ' ')}${r.v}`;
        return (
          <span key={r.k + r.v} className="em-typed-line" style={{ '--n': line.length } as CSSProperties}>
            <span className="em-typed-k">{r.k.padEnd(7, ' ')}</span>
            {r.v}
          </span>
        );
      })}
    </p>
  );
}

/* ── pens ─────────────────────────────────────────────────────────────────── */

function AskPen({ labels }: { labels: { g: string; eta: string; alt: string; q: string } }) {
  // The (g, eta) plane of Brunel's network. Only the question's point is drawn: the regime boundaries are what the run decides.
  const X = (g: number) => 56 + (g / 8) * 400;
  const Y = (e: number) => 214 - (e / 4) * 190;
  return (
    <svg className="em-pen" viewBox="0 0 480 270" role="img" aria-label={labels.alt} style={{ direction: 'ltr' }}>
      <g className="em-ax">
        <line x1={56} x2={456} y1={214} y2={214} />
        <line x1={56} x2={56} y1={24} y2={214} />
        {[0, 2, 4, 6, 8].map((g) => (
          <g key={g}>
            <line x1={X(g)} x2={X(g)} y1={214} y2={219} />
            <text x={X(g)} y={233} textAnchor="middle">
              {g}
            </text>
          </g>
        ))}
        {[0, 1, 2, 3, 4].map((e) => (
          <g key={e}>
            <line x1={51} x2={56} y1={Y(e)} y2={Y(e)} />
            <text x={46} y={Y(e) + 3.5} textAnchor="end">
              {e}
            </text>
          </g>
        ))}
        <text x={256} y={256} textAnchor="middle">
          {labels.g}
        </text>
        <text transform="translate(12 119) rotate(-90)" textAnchor="middle">
          {labels.eta}
        </text>
      </g>
      <line className="em-guide" x1={X(5)} x2={X(5)} y1={Y(2)} y2={214} />
      <line className="em-guide" x1={56} x2={X(5)} y1={Y(2)} y2={Y(2)} />
      <circle className="em-nib" cx={X(5)} cy={Y(2)} r={6} />
      <text className="em-lab" x={X(5)} y={Y(2) - 16} textAnchor="middle">
        {labels.q}
      </text>
    </svg>
  );
}

function PlanPen({ labels }: { labels: { delay: string; step: string; alt: string } }) {
  const x0 = 24;
  const w = 28;
  return (
    <svg className="em-pen" viewBox="0 0 480 170" role="img" aria-label={labels.alt} style={{ direction: 'ltr' }}>
      {Array.from({ length: 15 }, (_, i) => (
        <rect key={i} className="em-cell" x={x0 + i * w} y={70} width={w} height={34} />
      ))}
      <path className="em-brace" d={`M${x0} 56 v-8 h${15 * w} v8`} />
      <text className="em-lab" x={x0 + (15 * w) / 2} y={36} textAnchor="middle">
        {labels.delay}
      </text>
      <text className="em-lab" x={x0} y={128}>
        {labels.step}
      </text>
      <g className="em-ax">
        <text x={x0} y={150}>
          0
        </text>
        <text x={x0 + 15 * w} y={150} textAnchor="end">
          1.5 ms
        </text>
      </g>
    </svg>
  );
}

function BudgetPen({ items, alt }: { items: { label: string; value: number; text: string }[]; alt: string }) {
  const X = (d: number) => 24 + (d / 12) * 432;
  return (
    <svg className="em-pen" viewBox="0 0 480 300" role="img" aria-label={alt} style={{ direction: 'ltr' }}>
      {Array.from({ length: 13 }, (_, d) => (
        <g key={d}>
          <line className={d % 3 === 0 ? 'em-gl em-gl--major' : 'em-gl'} x1={X(d)} x2={X(d)} y1={10} y2={256} />
          {d % 3 === 0 ? (
            <text className="em-num" x={X(d)} y={274} textAnchor="middle">
              <Pow n={d} />
            </text>
          ) : null}
        </g>
      ))}
      {items.map((it, i) => {
        const y = 52 + i * 58;
        const x = X(Math.log10(it.value));
        return (
          <g key={it.label}>
            <text className="em-lab" x={24} y={y - 16}>
              {it.label}
            </text>
            <line className="em-lane" x1={24} x2={456} y1={y} y2={y} />
            <path className="em-penline" d={`M24 ${y} H${x}`} />
            <path className="em-nib-shape" d={`M${x} ${y - 7} l7 7 l-7 7 l-7 -7 z`} />
            <text className="em-val" x={Math.min(x + 12, 450)} y={y - 12} textAnchor={x > 330 ? 'end' : 'start'}>
              {it.text}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

const BIN = 2; // ms
/** Population rate of the last 100 ms in 2 ms bins, Hz per neuron. */
function popRate(r: Raster): number[] {
  const from = r.T - 100;
  const bins = new Array<number>(100 / BIN).fill(0);
  for (const [t] of r.spikes) if (t >= from && t < r.T) bins[Math.min(bins.length - 1, Math.floor((t - from) / BIN))]! += 1;
  return bins.map((c) => c / r.n / (BIN / 1000));
}

function RunPen({
  r,
  labels,
}: {
  r: Raster;
  labels: { idx: string; rate: string; time: string; alt: string; ex: string; inh: string };
}) {
  const from = r.T - 100;
  const rates = useMemo(() => popRate(r), [r]);
  const dots = useMemo(() => r.spikes.filter(([t, i]) => t >= from && i % 4 === 0), [r, from]);
  const Y = (t: number) => 34 + (t / 100) * 330;
  const XI = (i: number) => 44 + (i / r.n) * 250;
  const XR = (hz: number) => 330 + (Math.min(hz, 40) / 40) * 140;
  return (
    <svg className="em-pen" viewBox="0 0 480 430" role="img" aria-label={labels.alt} style={{ direction: 'ltr' }}>
      <g className="em-ax">
        <rect className="em-box" x={44} y={34} width={250} height={330} />
        <rect className="em-box" x={330} y={34} width={140} height={330} />
        {[0, 25, 50, 75, 100].map((t) => (
          <g key={t}>
            <line x1={39} x2={44} y1={Y(t)} y2={Y(t)} />
            <text x={34} y={Y(t) + 3.5} textAnchor="end">
              {t}
            </text>
          </g>
        ))}
        {[0, 10, 20, 30, 40].map((hz) => (
          <g key={hz}>
            <line x1={XR(hz)} x2={XR(hz)} y1={364} y2={369} />
            <text x={XR(hz)} y={381} textAnchor="middle">
              {hz}
            </text>
          </g>
        ))}
        <text x={169} y={396} textAnchor="middle">
          {labels.idx}
        </text>
        <text x={400} y={396} textAnchor="middle">
          {labels.rate}
        </text>
        <text transform="translate(8 199) rotate(-90)" textAnchor="middle">
          {labels.time}
        </text>
        <text x={XI(0) + 4} y={26}>
          {labels.ex}
        </text>
        <text x={XI(r.n) - 4} y={26} textAnchor="end">
          {labels.inh}
        </text>
      </g>
      <line className="em-guide" x1={XI(r.nE)} x2={XI(r.nE)} y1={34} y2={364} />
      {dots.map(([t, i], k) => (
        <rect key={k} className={i >= r.nE ? 'em-dot em-dot--i' : 'em-dot'} x={Math.round(XI(i) * 10) / 10} y={Math.round(Y(t - from) * 10) / 10} width={1.2} height={1.2} />
      ))}
      <path
        className="em-penline em-penline--0"
        d={rates.map((hz, k) => `${k ? 'L' : 'M'}${Math.round(XR(hz) * 10) / 10} ${Math.round(Y((k + 0.5) * BIN) * 10) / 10}`).join('')}
      />
    </svg>
  );
}

function CheckPen({
  a,
  b,
  labels,
}: {
  a: Raster;
  b: Raster | null;
  labels: { rate: string; time: string; alt: string; s1: string; s2: string };
}) {
  const ra = useMemo(() => popRate(a), [a]);
  const rb = useMemo(() => (b ? popRate(b) : null), [b]);
  const Y = (t: number) => 34 + (t / 100) * 300;
  const X = (hz: number) => 44 + (Math.min(hz, 40) / 40) * 410;
  const path = (rs: number[]) =>
    rs.map((hz, k) => `${k ? 'L' : 'M'}${Math.round(X(hz) * 10) / 10} ${Math.round(Y((k + 0.5) * BIN) * 10) / 10}`).join('');
  return (
    <svg className="em-pen" viewBox="0 0 480 400" role="img" aria-label={labels.alt} style={{ direction: 'ltr' }}>
      <g className="em-ax">
        <rect className="em-box" x={44} y={34} width={410} height={300} />
        {[0, 25, 50, 75, 100].map((t) => (
          <g key={t}>
            <line x1={39} x2={44} y1={Y(t)} y2={Y(t)} />
            <text x={34} y={Y(t) + 3.5} textAnchor="end">
              {t}
            </text>
          </g>
        ))}
        {[0, 10, 20, 30, 40].map((hz) => (
          <g key={hz}>
            <line x1={X(hz)} x2={X(hz)} y1={334} y2={339} />
            <text x={X(hz)} y={351} textAnchor="middle">
              {hz}
            </text>
          </g>
        ))}
        <text x={249} y={370} textAnchor="middle">
          {labels.rate}
        </text>
        <text transform="translate(8 184) rotate(-90)" textAnchor="middle">
          {labels.time}
        </text>
        <text x={48} y={392}>{`── ${labels.s1}`}</text>
        <text x={250} y={392}>{`- - ${labels.s2}`}</text>
      </g>
      <path className="em-penline em-penline--0" d={path(ra)} />
      {rb ? <path className="em-penline em-penline--1" d={path(rb)} /> : null}
    </svg>
  );
}


/* ── the page ─────────────────────────────────────────────────────────────── */

export default function EmulatorPage() {
  const { t } = useTranslation('c-rmhtech');
  const root = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState<Stage>('ask');
  const first = useMemo(() => brunelRaster(BRUNEL_MINI), []);
  // The second seed is a second run of the same miniature: computed when the browser is idle, so the page paints first.
  const [second, setSecond] = useState<Raster | null>(null);
  useEffect(() => {
    const run = () => setSecond(brunelRaster({ ...BRUNEL_MINI, seed: BRUNEL_MINI.seed + 1 }));
    const ric = (window as unknown as { requestIdleCallback?: (cb: () => void) => number }).requestIdleCallback;
    const id = ric ? ric(run) : window.setTimeout(run, 300);
    return () => {
      if (!ric) window.clearTimeout(id);
    };
  }, []);

  // Which step is in view: the last chapter whose top has passed the upper third of the viewport.
  useEffect(() => {
    const el = root.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) setActive(e.target.getAttribute('data-stage') as Stage);
      },
      { rootMargin: '-30% 0px -60% 0px' },
    );
    el.querySelectorAll('[data-stage]').forEach((s) => io.observe(s));
    return () => io.disconnect();
  }, []);

  const e = estimateCompute({ ...COMPUTE_DEFAULTS, neurons: 12_500, synapsesPerNeuron: 1_250, rateHz: 5, ranks: 1 });
  const stats = (r: Raster) => ({ rate: r.rate.toFixed(1), cv: r.cv.toFixed(2) });
  const A = stats(first);
  const B = second ? stats(second) : null;
  const names: Record<Stage, string> = {
    ask: t('emu.key.ask', { defaultValue: 'Ask' }),
    plan: t('emu.key.plan', { defaultValue: 'Plan' }),
    budget: t('emu.key.budget', { defaultValue: 'Budget' }),
    run: t('emu.key.run', { defaultValue: 'Run' }),
    check: t('emu.key.check', { defaultValue: 'Check' }),
    log: t('emu.key.log', { defaultValue: 'Log' }),
  };
  const rateLabel = t('emu.pen.rate', { defaultValue: 'population rate (Hz per neuron)' });

  /** One step of the run: a numbered chapter, its name and title on ruled lines, the body, the typed record lines. */
  const step = (
    stage: Stage,
    i: number,
    title: string,
    body: string,
    media: ReactNode,
    extra?: { k: string; v: string }[],
  ) => (
    <div className="em-step" id={`emu-${stage}`} data-stage={stage}>
      <Chapter
        n={String(i + 1).padStart(2, '0')}
        id={`emu-${stage}-h`}
        lines={[names[stage], title]}
        body={<p>{body}</p>}
        media={<div className="em-print">{media}</div>}
        flip={i % 2 === 1}
      >
        <Typed part={stage} extra={extra} />
      </Chapter>
    </div>
  );

  return (
    <AiPage id="emulator" ground="paper">
      <div ref={root} className="em">
        <Band ground="paper" width="wide" className="em-open" labelledBy="ai-h1">
          <Hero
            eyebrow={t('emu.eyebrow', { defaultValue: 'Runs you can repeat' })}
            title={t('emu.hero.title', { defaultValue: 'The Emulator' })}
            turn={t('emu.hero.turn', { defaultValue: 'One run, end to end.' })}
            lede={t('emu.hero.line', {
              defaultValue:
                'A simulation co-scientist. It proposes models, picks integrators and time steps, sizes the compute, runs and validates, and logs every run. Here is one, end to end.',
            })}
            actions={
              <>
                <Link to="/adaptive-intelligence/contact" className="ai-btn">
                  {t('request-access', { defaultValue: 'Request access' })}
                </Link>
                <a href="#emu-ask" className="ai-more">
                  {t('emu.hero.follow', { defaultValue: 'Follow the run' })}
                  <Chevron />
                </a>
              </>
            }
          />
          <dl className="em-facts" data-rise="">
            <div>
              <dt>{t('emu.spec.feed', { defaultValue: 'Paper feed' })}</dt>
              <dd>{t('emu.spec.feed.v', { defaultValue: 'your scroll' })}</dd>
            </div>
            <div>
              <dt>{t('emu.spec.marks', { defaultValue: 'Event marks' })}</dt>
              <dd>{t('emu.spec.marks.v', { defaultValue: '6: ask to log' })}</dd>
            </div>
            <div>
              <dt>{t('emu.spec.pens', { defaultValue: 'Pens' })}</dt>
              <dd>{t('emu.spec.pens.v', { defaultValue: 'budget, spikes, rate, second seed' })}</dd>
            </div>
            <div>
              <dt>{t('emu.spec.src', { defaultValue: 'Source' })}</dt>
              <dd>{t('emu.spec.src.v', { defaultValue: 'computed when the page loaded' })}</dd>
            </div>
          </dl>
        </Band>

        <Band ground="screen" width="wide" className="em-run" labelledBy="emu-steps-h">
          <SectionHead
            id="emu-steps-h"
            align="center"
            eyebrow={t('emu.steps.eyebrow', { defaultValue: 'The run' })}
            title={t('emu.steps.title', { defaultValue: 'Six steps from question to record' })}
          />
          <nav className="em-keys" aria-label={t('emu.keys.label', { defaultValue: 'Event marks' })}>
            <ol>
              {ORDER.map((s, i) => (
                <li key={s}>
                  <a href={`#emu-${s}`} aria-current={active === s ? 'step' : undefined}>
                    <span className="em-key-arrow" aria-hidden="true">
                      {active === s ? '▸' : ' '}
                    </span>
                    <span className="em-key-n" aria-hidden="true">
                      {i + 1}{' '}
                    </span>
                    {names[s]}
                  </a>
                </li>
              ))}
            </ol>
          </nav>

          {step(
            'ask',
            0,
            t('emu.ask.title', { defaultValue: 'A question, in plain terms' }),
            t('emu.ask.body', {
              defaultValue:
                'You ask which dynamical regime a balanced excitatory–inhibitory network of leaky integrate-and-fire neurons is in when inhibition is five times as strong as excitation and the external drive is twice threshold. The Emulator restates it as a measurable claim before it does anything.',
            }),
            <AskPen
              labels={{
                g: t('emu.pen.g', { defaultValue: 'inhibition strength g' }),
                eta: t('emu.pen.eta', { defaultValue: 'external drive / threshold' }),
                q: t('emu.pen.q', { defaultValue: 'the question: g = 5, drive 2' }),
                alt: t('emu.pen.ask.alt', {
                  defaultValue:
                    'A plane of inhibition strength g from 0 to 8 against external drive relative to threshold from 0 to 4, with one point marked at g equal 5 and drive equal 2: the question. Where the regimes lie is what the run decides.',
                }),
              }}
            />,
          )}

          {step(
            'plan',
            1,
            t('emu.plan.title', { defaultValue: 'It chooses a model and an integrator, and says why' }),
            t('emu.plan.body', {
              defaultValue:
                'Leaky integrate-and-fire, because the question is about network dynamics and not channels. Exponential Euler, because it is exact between spikes. A step of 0.1 ms, which divides the 1.5 ms synaptic delay into 15 whole steps. The plan, with its seed, is hashed before any spike exists.',
            }),
            <PlanPen
              labels={{
                delay: t('emu.pen.delay', { defaultValue: 'synaptic delay, 1.5 ms' }),
                step: t('emu.pen.step', { defaultValue: '15 whole steps of 0.1 ms' }),
                alt: t('emu.pen.plan.alt', {
                  defaultValue:
                    'Fifteen cells in a row, each one time step of 0.1 ms, spanning the 1.5 millisecond synaptic delay.',
                }),
              }}
            />,
          )}

          {step(
            'budget',
            2,
            t('emu.budget.title', { defaultValue: 'It prices the run before spending anything' }),
            t('emu.budget.body', {
              defaultValue:
                'Neurons, in-degree, rate and step give memory, synaptic events per second and FLOP per second. If the number does not fit the named hardware, the Emulator proposes a smaller network or a coarser step and states what that costs in accuracy.',
            }),
            <>
              <p className="em-cap">
                {t('emu.budget.lede', {
                  defaultValue:
                    'For Brunel’s 12,500 neurons with 1,250 inputs each, firing at 5 Hz, stepped at 0.1 ms, the formula on the compute page gives:',
                })}
              </p>
              <BudgetPen
                alt={t('emu.pen.budget.alt', {
                  defaultValue:
                    'Four pens on a logarithmic scale, one division per decade: synapses, memory, synaptic events per second and FLOP per second. The values are listed in the text below.',
                })}
                items={[
                  {
                    label: t('emu.budget.synapses', { defaultValue: 'Synapses' }),
                    value: e.synapses,
                    text: formatSi(e.synapses, ''),
                  },
                  {
                    label: t('emu.budget.memory', { defaultValue: 'Memory' }),
                    value: e.memoryBytes,
                    text: formatSi(e.memoryBytes, 'B'),
                  },
                  {
                    label: t('emu.budget.events', { defaultValue: 'Synaptic events per second' }),
                    value: e.eventsPerSecond,
                    text: formatSi(e.eventsPerSecond, 'events/s'),
                  },
                  {
                    label: t('emu.budget.flops', { defaultValue: 'FLOP per second, real time' }),
                    value: e.flopPerSecond,
                    text: formatSi(e.flopPerSecond, 'FLOP/s'),
                  },
                ]}
              />
              <dl className="ai-sr">
                <dt>{t('emu.budget.synapses', { defaultValue: 'Synapses' })}</dt>
                <dd>{formatSi(e.synapses, '')}</dd>
                <dt>{t('emu.budget.memory', { defaultValue: 'Memory' })}</dt>
                <dd>{formatSi(e.memoryBytes, 'B')}</dd>
                <dt>{t('emu.budget.events', { defaultValue: 'Synaptic events per second' })}</dt>
                <dd>{formatSi(e.eventsPerSecond, 'events/s')}</dd>
                <dt>{t('emu.budget.flops', { defaultValue: 'FLOP per second, real time' })}</dt>
                <dd>{formatSi(e.flopPerSecond, 'FLOP/s')}</dd>
              </dl>
            </>,
          )}

          {step(
            'run',
            3,
            t('emu.run.title', { defaultValue: 'It runs, and records as it goes' }),
            t('emu.run.body', {
              defaultValue:
                'Spikes and state are written with their hashes as they appear. The first part of the run is discarded as transient, and the rest is what the statistics are computed on.',
            }),
            <>
              <p className="em-cap">
                {t('emu.raster.lede2', {
                  defaultValue:
                    'This miniature, 800 excitatory and 200 inhibitory neurons at g = 7 and drive 1 (a smaller, different point than the question, to keep the page light), was simulated when the page loaded with the same equations and the seed in the record.',
                })}
              </p>
              <RunPen
                r={first}
                labels={{
                  idx: t('emu.pen.idx', { defaultValue: 'neuron index' }),
                  rate: rateLabel,
                  time: t('emu.pen.time.last', { defaultValue: 'time (ms, last 100 ms of the run)' }),
                  ex: t('emu.pen.ex', { defaultValue: 'excitatory' }),
                  inh: t('emu.pen.inh', { defaultValue: 'inhibitory' }),
                  alt: t('fig.raster.alt', {
                    defaultValue:
                      'Spike raster of a miniature balanced network: excitatory neurons below the line, inhibitory above.',
                  }),
                }}
              />
              <p className="em-cap">
                {t('fig.raster.caption', {
                  defaultValue:
                    '{{n}} neurons, every fourth drawn. Measured over the second half of the run: mean rate {{rate}} Hz, mean CV of inter-spike intervals {{cv}}. A CV near 1 would mean Poisson-like irregularity; this miniature is more regular than that, so the Emulator would not label it asynchronous irregular without the full-size run.',
                  n: first.n,
                  rate: A.rate,
                  cv: A.cv,
                })}
              </p>
            </>,
          )}

          {step(
            'check',
            4,
            t('emu.check.title', { defaultValue: 'It tries to break its own answer' }),
            t('emu.check.body', {
              defaultValue:
                'It repeats the run at half the step and with a second seed. If the regime label, the rate or the irregularity changes beyond the tolerance written in the plan, the answer is reported as unstable.',
            }),
            <>
              <p className="em-cap" role="status">
                {B
                  ? t('emu.check.cap', {
                      defaultValue:
                        'The same miniature with a second seed, laid over the first. Rates {{ra}} and {{rb}} Hz, irregularity {{ca}} and {{cb}}. The half-step run is not drawn here.',
                      ra: A.rate,
                      rb: B.rate,
                      ca: A.cv,
                      cb: B.cv,
                    })
                  : t('emu.check.wait', { defaultValue: 'Running the second seed.' })}
              </p>
              <CheckPen
                a={first}
                b={second}
                labels={{
                  rate: rateLabel,
                  time: t('emu.pen.time.last', { defaultValue: 'time (ms, last 100 ms of the run)' }),
                  s1: t('emu.pen.seed1', { defaultValue: 'seed 2000' }),
                  s2: t('emu.pen.seed2', { defaultValue: 'seed 2001' }),
                  alt: t('emu.pen.check.alt', {
                    defaultValue:
                      'Population firing rate against time for two seeds of the same miniature network, one solid and one dashed, drawn over each other.',
                  }),
                }}
              />
            </>,
            [
              {
                k: 'seed',
                v: B ? `2000 ${A.rate} Hz CV ${A.cv} · 2001 ${B.rate} Hz CV ${B.cv}` : `2000 ${A.rate} Hz CV ${A.cv}`,
              },
            ],
          )}

          {step(
            'log',
            5,
            t('emu.log.title', { defaultValue: 'It writes the entry' }),
            t('emu.log.body', {
              defaultValue:
                'The run joins the Ledger, chained to the one before it. Anyone with the entry can execute it again and compare output hashes.',
            }),
            <>
              <p className="em-cap">
                {t('emu.card.caption', { defaultValue: 'An illustrative run record (hashes shortened and invented)' })}
              </p>
              <pre className="em-card" dir="ltr">
                {CARD.map((r) => `${r.k.padEnd(7, ' ')}${r.v}`).join('\n')}
              </pre>
              <Link to="/adaptive-intelligence/ledger" className="ai-more">
                {t('emu.hero.ledger', { defaultValue: 'See the record it writes' })}
                <Chevron />
              </Link>
            </>,
          )}
        </Band>

        <Band ground="paper" width="wide" className="em-limits" labelledBy="emu-limits-h">
          <SectionHead id="emu-limits-h" title={t('emu.limits.title', { defaultValue: 'What the Emulator does not decide' })} />
          <Tiles>
            <Tile
              span={4}
              eyebrow="01"
              title={t('emu.limits.q.title', { defaultValue: 'It does not choose your question.' })}
              body={
                <p>
                  {t('emu.limits.q.body', {
                    defaultValue:
                      'It will tell you a model cannot answer a question, such as asking a point neuron about dendrites. It will not tell you the question is worth asking.',
                  })}
                </p>
              }
            />
            <Tile
              span={4}
              eyebrow="02"
              title={t('emu.limits.t.title', { defaultValue: 'It does not make a model true.' })}
              body={
                <p>
                  {t('emu.limits.t.body', {
                    defaultValue:
                      'It checks that a simulation solves its equations accurately and repeatably. Whether the equations describe a brain is a separate question that it does not answer.',
                  })}
                </p>
              }
            />
            <Tile
              span={4}
              tone="stage"
              eyebrow="03"
              title={t('emu.limits.c.title', { defaultValue: 'It makes no claim about minds.' })}
              body={
                <p>
                  {t('emu.limits.c.body', {
                    defaultValue:
                      'It simulates equations. Nothing it produces is evidence that a simulation experiences anything.',
                  })}
                </p>
              }
            />
          </Tiles>
        </Band>

        <Band ground="sheet" width="base" className="em-close" labelledBy="emu-close-h">
          <Cta
            id="emu-close-h"
            title={t('emu.close.line', { defaultValue: 'Run it, then try to break it.' })}
            actions={
              <>
                <Link to="/adaptive-intelligence/contact" className="ai-btn">
                  {t('request-access', { defaultValue: 'Request access' })}
                </Link>
                <Link to="/adaptive-intelligence/method" className="ai-more">
                  {t('emu.close.method', { defaultValue: 'What “matches” means' })}
                  <Chevron />
                </Link>
              </>
            }
          />
        </Band>
      </div>
    </AiPage>
  );
}
