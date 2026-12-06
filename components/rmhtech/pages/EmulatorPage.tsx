/**
 * The Emulator: one simulation run, end to end. A pinned scene follows a
 * Brunel-network question through proposal, budget, run, validation and the
 * Ledger entry, while the run card lights the row each step writes. The budget
 * and the raster are computed live; then what the Emulator does not decide.
 */
import { useTranslation } from 'react-i18next';
import { AgenticBuild, ClipReveal } from '@/components/venture-fx';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Frame, Gear, PunchCard } from '../ornament/Specimens';
import { PinnedScene } from '../motion/PinnedScene';
import type { SceneBuild } from '../motion/PinnedScene';
import { usePageMotion } from '../motion/usePageMotion';
import { RasterFigure } from '../Figures';
import { COMPUTE_DEFAULTS, estimateCompute, formatSi } from '@/lib/adaptive-intelligence/compute';

const CARD: { k: string; v: string; part: 'ask' | 'plan' | 'budget' | 'run' | 'check' | 'log' }[] = [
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
const ORDER = ['ask', 'plan', 'budget', 'run', 'check', 'log'] as const;

function RunCard() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <Frame as="figure" className="k-entry">
      <figcaption className="k-entry-cap">
        {t('emu.card.caption', { defaultValue: 'An illustrative run record (hashes shortened and invented)' })}
      </figcaption>
      <pre className="k-mono k-entry-pre">
        {CARD.map((row, i) => (
          <span key={i} className="k-entry-row" data-part={row.part}>
            <span className="k-entry-k">{row.k.padEnd(7, ' ')}</span>
            {row.v}
            {'\n'}
          </span>
        ))}
      </pre>
    </Frame>
  );
}

function buildRun({ tl, root }: SceneBuild) {
  const rows = Array.from(root.querySelectorAll<HTMLElement>('.k-entry-row'));
  ORDER.forEach((part, i) => {
    const on = rows.filter((r) => r.dataset.part === part);
    const off = rows.filter((r) => !on.includes(r));
    tl.to(off, { opacity: 0.28, duration: 0.25 }, i - 0.25).to(on, { opacity: 1, duration: 0.25 }, i - 0.25);
  });
}

function Walkthrough() {
  const { t } = useTranslation('c-rmhtech');
  const step = (no: string, title: string, body: string) => (
    <>
      <p className="k-step-no">{no}</p>
      <h3 className="k-heading">{title}</h3>
      <p className="k-body">{body}</p>
    </>
  );
  return (
    <PinnedScene
      className="k-anatomy"
      label={t('emu.walk.label', { defaultValue: 'One simulation run, step by step' })}
      stage={<RunCard />}
      onBuild={buildRun}
      steps={[
        {
          id: 'emu-ask',
          content: step(
            'I',
            t('emu.ask.title', { defaultValue: 'A question, in plain terms' }),
            t('emu.ask.body', {
              defaultValue:
                'You ask which dynamical regime a balanced excitatory–inhibitory network of leaky integrate-and-fire neurons is in when inhibition is five times as strong as excitation and the external drive is twice threshold. The Emulator restates it as a measurable claim before it does anything.',
            }),
          ),
        },
        {
          id: 'emu-plan',
          content: step(
            'II',
            t('emu.plan.title', { defaultValue: 'It chooses a model and an integrator, and says why' }),
            t('emu.plan.body', {
              defaultValue:
                'Leaky integrate-and-fire, because the question is about network dynamics and not channels. Exponential Euler, because it is exact between spikes. A step of 0.1 ms, which divides the 1.5 ms synaptic delay into 15 whole steps. The plan, with its seed, is hashed before any spike exists.',
            }),
          ),
        },
        {
          id: 'emu-budget',
          content: step(
            'III',
            t('emu.budget.title', { defaultValue: 'It prices the run before spending anything' }),
            t('emu.budget.body', {
              defaultValue:
                'Neurons, in-degree, rate and step give memory, synaptic events per second and FLOP per second. If the number does not fit the named hardware, the Emulator proposes a smaller network or a coarser step and states what that costs in accuracy.',
            }),
          ),
        },
        {
          id: 'emu-run',
          content: step(
            'IV',
            t('emu.run.title', { defaultValue: 'It runs, and records as it goes' }),
            t('emu.run.body', {
              defaultValue:
                'Spikes and state are written with their hashes as they appear. The first part of the run is discarded as transient, and the rest is what the statistics are computed on.',
            }),
          ),
        },
        {
          id: 'emu-check',
          content: step(
            'V',
            t('emu.check.title', { defaultValue: 'It tries to break its own answer' }),
            t('emu.check.body', {
              defaultValue:
                'It repeats the run at half the step and with a second seed. If the regime label, the rate or the irregularity changes beyond the tolerance written in the plan, the answer is reported as unstable.',
            }),
          ),
        },
        {
          id: 'emu-log',
          content: step(
            'VI',
            t('emu.log.title', { defaultValue: 'It writes the entry' }),
            t('emu.log.body', {
              defaultValue:
                'The run joins the Ledger, chained to the one before it. Anyone with the entry can execute it again and compare output hashes.',
            }),
          ),
        },
      ]}
    />
  );
}

function Budget() {
  const { t } = useTranslation('c-rmhtech');
  const e = estimateCompute({ ...COMPUTE_DEFAULTS, neurons: 12_500, synapsesPerNeuron: 1_250, rateHz: 5, ranks: 1 });
  return (
    <section className="k-sec" aria-labelledby="budget-h">
      <div className="k-wrap">
        <PlateHead
          id="budget-h"
          plate="I"
          family="Computatio"
          title={t('emu.budget.h', { defaultValue: 'The budget for the full network' })}
          lede={t('emu.budget.lede', {
            defaultValue:
              'For Brunel’s 12,500 neurons with 1,250 inputs each, firing at 5 Hz, stepped at 0.1 ms, the formula on the compute page gives:',
          })}
        />
        <AgenticBuild
          agents={[
            { name: t('emu.agent.sizer', { defaultValue: 'Sizer' }), color: '#43b39a', ink: '#030504' },
            { name: t('emu.agent.auditor', { defaultValue: 'Auditor' }), color: '#c8794a', ink: '#030504' },
          ]}
        >
        <dl className="k-facts">
          <div data-fx-build="">
            <dt>{t('emu.budget.synapses', { defaultValue: 'Synapses' })}</dt>
            <dd>{formatSi(e.synapses, '')}</dd>
          </div>
          <div data-fx-build="">
            <dt>{t('emu.budget.memory', { defaultValue: 'Memory' })}</dt>
            <dd>{formatSi(e.memoryBytes, 'B')}</dd>
          </div>
          <div data-fx-build="">
            <dt>{t('emu.budget.events', { defaultValue: 'Synaptic events per second' })}</dt>
            <dd>{formatSi(e.eventsPerSecond, 'events/s')}</dd>
          </div>
          <div data-fx-build="">
            <dt>{t('emu.budget.flops', { defaultValue: 'FLOP per second, real time' })}</dt>
            <dd>{formatSi(e.flopPerSecond, 'FLOP/s')}</dd>
          </div>
        </dl>
        </AgenticBuild>
      </div>
    </section>
  );
}

function Raster() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="k-sec" aria-labelledby="raster-h">
      <div className="k-wrap">
        <PlateHead
          id="raster-h"
          plate="II"
          family="Spicula"
          title={t('emu.raster.h', { defaultValue: 'A run you can see' })}
          lede={t('emu.raster.lede', {
            defaultValue:
              'This miniature, 1,000 excitatory and 200 inhibitory neurons, was simulated when the page loaded, with the same equations as above and the seed in the record.',
          })}
        />
        <ClipReveal shape="wipe" duration={1.1}>
        <RasterFigure
          labels={{
            x: t('fig.raster.x', { defaultValue: 'time (ms, last 100 ms of the run)' }),
            y: t('fig.raster.y', { defaultValue: 'neuron index' }),
            alt: t('fig.raster.alt', {
              defaultValue:
                'Spike raster of a miniature balanced network: excitatory neurons below the line, inhibitory above.',
            }),
          }}
          caption={({ rate, cv, n }) =>
            t('fig.raster.caption', {
              defaultValue:
                '{{n}} neurons, every fourth drawn. Measured over the second half of the run: mean rate {{rate}} Hz, mean CV of inter-spike intervals {{cv}}. A CV near 1 would mean Poisson-like irregularity; this miniature is more regular than that, so the Emulator would not label it asynchronous irregular without the full-size run.',
              n,
              rate: rate.toFixed(1),
              cv: cv.toFixed(2),
            })
          }
        />
        </ClipReveal>
      </div>
    </section>
  );
}

function Limits() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="k-sec" aria-labelledby="emu-limits-h">
      <div className="k-wrap k-split">
        <div className="k-split-specimen" aria-hidden="true">
          <Gear teeth={22} className="k-big-specimen" draw />
        </div>
        <div>
          <PlateHead
            id="emu-limits-h"
            plate="III"
            family="Limites"
            title={t('emu.limits.title', { defaultValue: 'What the Emulator does not decide' })}
          />
          <ul className="k-limits" data-stagger="">
            <li>
              <strong>{t('emu.limits.q.title', { defaultValue: 'It does not choose your question.' })}</strong>{' '}
              {t('emu.limits.q.body', {
                defaultValue:
                  'It will tell you a model cannot answer a question, such as asking a point neuron about dendrites. It will not tell you the question is worth asking.',
              })}
            </li>
            <li>
              <strong>{t('emu.limits.t.title', { defaultValue: 'It does not make a model true.' })}</strong>{' '}
              {t('emu.limits.t.body', {
                defaultValue:
                  'It checks that a simulation solves its equations accurately and repeatably. Whether the equations describe a brain is a separate question that it does not answer.',
              })}
            </li>
            <li>
              <strong>{t('emu.limits.c.title', { defaultValue: 'It makes no claim about minds.' })}</strong>{' '}
              {t('emu.limits.c.body', {
                defaultValue:
                  'It simulates equations. Nothing it produces is evidence that a simulation experiences anything.',
              })}
            </li>
          </ul>
        </div>
      </div>
    </section>
  );
}

export default function EmulatorPage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="I"
        family="Automaton"
        title={t('emu.hero.title', { defaultValue: 'The Emulator' })}
        line={t('emu.hero.line', {
          defaultValue:
            'A simulation co-scientist. It proposes models, picks integrators and time steps, sizes the compute, runs and validates, and logs every run. Here is one, end to end.',
        })}
        specimen={<PunchCard text="Emulator" className="k-phero-svg" />}
      >
        <Cta to="/adaptive-intelligence/ledger" variant="line">
          {t('emu.hero.ledger', { defaultValue: 'See the record it writes' })}
        </Cta>
      </PageHero>
      <Walkthrough />
      <Divider />
      <Budget />
      <Raster />
      <Divider />
      <Limits />
      <ClosingBand line={t('emu.close.line', { defaultValue: 'Run it, then try to break it.' })}>
        <Cta to="/adaptive-intelligence/contact">{t('request-access', { defaultValue: 'Request access' })}</Cta>
        <Cta to="/adaptive-intelligence/method" variant="line">
          {t('emu.close.method', { defaultValue: 'What “matches” means' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
