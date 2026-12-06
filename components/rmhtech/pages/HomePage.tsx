/**
 * Adaptive Intelligence — home. The hero cartouche; a pinned scale ladder that
 * climbs from one neuron to a human brain, with the compute each rung needs
 * (computed from lib/adaptive-intelligence/compute.ts, assumptions shown); the
 * Emulator loop; the Ledger in one line; the simulations; the close.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { ClosingBand, Cta, PlateHead, inStyle } from '../shared';
import { Divider, Frame, GiltMark, Neuron, PunchCard, Specimen } from '../ornament/Specimens';
import { PinnedScene } from '../motion/PinnedScene';
import type { SceneBuild } from '../motion/PinnedScene';
import { usePageMotion } from '../motion/usePageMotion';
import { useSimulations } from '../simulations';
import { RUNGS, formatSi, rungEstimate } from '@/lib/adaptive-intelligence/compute';
import type { Rung } from '@/lib/adaptive-intelligence/compute';

function Hero() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="k-hero">
      <div className="k-hero-specimen" aria-hidden="true">
        <Neuron seed={4} depth={5} className="k-hero-rad" />
      </div>
      <div className="k-wrap k-hero-grid">
        <Frame className="k-hero-frame">
          <GiltMark className="k-hero-mark k-in" />
          <p className="k-eyebrow k-in" style={inStyle(1)}>
            {t('home.eyebrow', { defaultValue: 'A brain-simulation lab' })}
          </p>
          <h1 className="k-display k-in" style={inStyle(2)}>
            {t('home.hero-heading', { defaultValue: 'The future is neural.' })}{' '}
            <em>{t('home.hero-we', { defaultValue: 'We compute it.' })}</em>
          </h1>
          <p className="k-lede k-in" style={inStyle(3)}>
            {t('home.hero-sub', {
              defaultValue:
                'One brain, simulated one spike at a time. We build software that runs nervous systems on computers, and an Emulator that proposes, runs and validates the simulations, with every run recorded so anyone can repeat it.',
            })}
          </p>
          <div className="k-actions k-in" style={inStyle(4)}>
            <Cta to="/adaptive-intelligence/emulator">{t('home.see-emulator', { defaultValue: 'Watch a run' })}</Cta>
            <Cta to="/adaptive-intelligence/compute" variant="line">
              {t('home.see-compute', { defaultValue: 'Size a simulation' })}
            </Cta>
          </div>
        </Frame>
      </div>
      <div className="k-cue" aria-hidden="true">
        <span>{t('scroll', { defaultValue: 'Scroll' })}</span>
        <span className="k-cue-line" />
      </div>
    </section>
  );
}

function useRungText() {
  const { t } = useTranslation('c-rmhtech');
  const text: Record<Rung['id'], { name: string; today: string; source: string }> = {
    neuron: {
      name: t('home.rung.neuron.name', { defaultValue: 'One neuron' }),
      today: t('home.rung.neuron.today', {
        defaultValue:
          'Routine since Hodgkin and Huxley. A single conductance-based cell runs far faster than real time on a laptop; the open question is the parameters, not the speed.',
      }),
      source: 'Hodgkin & Huxley 1952',
    },
    brunel: {
      name: t('home.rung.brunel.name', { defaultValue: 'A Brunel network' }),
      today: t('home.rung.brunel.today', {
        defaultValue:
          '12,500 leaky integrate-and-fire neurons, 10,000 excitatory and 2,500 inhibitory, each with 1,250 inputs. A textbook network, and the first regime-classification test the Emulator runs.',
      }),
      source: 'Brunel 2000',
    },
    microcircuit: {
      name: t('home.rung.microcircuit.name', { defaultValue: 'A cortical microcircuit' }),
      today: t('home.rung.microcircuit.today', {
        defaultValue:
          '77,169 neurons and about 0.3 billion synapses: one square millimetre of cortex in eight populations. Full-scale runs are feasible on a cluster and are used to benchmark simulators.',
      }),
      source: 'Potjans & Diesmann 2014',
    },
    worm: {
      name: t('home.rung.worm.name', { defaultValue: 'C. elegans' }),
      today: t('home.rung.worm.today', {
        defaultValue:
          '302 neurons, wired and counted. The graph is small enough to simulate on a phone; what is missing is not the wiring but the strengths, signs and timescales of the connections.',
      }),
      source: 'White et al. 1986',
    },
    fly: {
      name: t('home.rung.fly.name', { defaultValue: 'A fly brain' }),
      today: t('home.rung.fly.today', {
        defaultValue:
          'The FlyWire reconstruction gives the wiring of an adult fly brain, about 139,000 neurons and more than 50 million synapses. Simulating the whole graph is within reach of one cluster; knowing what each connection does is not.',
      }),
      source: 'Dorkenwald et al. 2024',
    },
    mouse: {
      name: t('home.rung.mouse.name', { defaultValue: 'A mouse brain' }),
      today: t('home.rung.mouse.today', {
        defaultValue:
          'Tens of millions of neurons, order of magnitude. No complete mouse connectome exists yet, so a simulation at this scale would be of statistics, not of a particular animal.',
      }),
      source: '',
    },
    human: {
      name: t('home.rung.human.name', { defaultValue: 'A human brain' }),
      today: t('home.rung.human.today', {
        defaultValue:
          'About 86 billion neurons. Whole-brain emulation of a human has not been achieved and nobody has a wiring diagram to emulate. The number below is what a simple point-neuron model would cost, and a lower bound on anything real.',
      }),
      source: 'Azevedo et al. 2009',
    },
  };
  return text;
}

function LadderStage() {
  // A log scale: bar length is log10 of the neuron count, 0 to 11.
  return (
    <svg className="k-ladder-svg" viewBox="0 0 320 300" aria-hidden="true" focusable="false">
      {RUNGS.map((r, i) => {
        const len = Math.max(6, (Math.log10(Math.max(1, r.neurons)) / 11) * 220);
        return (
          <g key={r.id} className="k-rung" data-i={i}>
            <rect x={14} y={14 + i * 40} width={len} height={18} rx={2} />
            <text x={14 + len + 8} y={14 + i * 40 + 13} className="k-rung-n">
              {r.neurons >= 1000 ? r.neurons.toExponential(1).replace('e+', '×10^') : r.neurons}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

function buildLadder({ tl, root }: SceneBuild) {
  const bars = Array.from(root.querySelectorAll<SVGGElement>('.k-rung'));
  bars.forEach((bar, i) => {
    const others = bars.filter((b) => b !== bar);
    tl.to(others, { opacity: 0.22, duration: 0.25 }, i - 0.25).to(bar, { opacity: 1, duration: 0.25 }, i - 0.25);
  });
}

function ScaleLadder() {
  const { t } = useTranslation('c-rmhtech');
  const lf = useLocaleFormat();
  const text = useRungText();
  const steps = RUNGS.map((r, i) => {
    const e = rungEstimate(r);
    return {
      id: `rung-${r.id}`,
      content: (
        <>
          <p className="k-step-no">{['I', 'II', 'III', 'IV', 'V', 'VI', 'VII'][i]}</p>
          <h3 className="k-heading">{text[r.id].name}</h3>
          <p className="k-body">{text[r.id].today}</p>
          <dl className="k-rung-facts">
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
          <p className="k-small">
            {text[r.id].source ? `${text[r.id].source}` : ''}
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
        </>
      ),
    };
  });
  return (
    <PinnedScene
      className="k-ladder"
      label={t('home.ladder.label', { defaultValue: 'The scale ladder, from one neuron to a human brain' })}
      steps={steps}
      stage={<LadderStage />}
      onBuild={buildLadder}
    />
  );
}

function LadderNote() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="k-sec" aria-labelledby="ladder-h">
      <div className="k-wrap">
        <PlateHead
          id="ladder-h"
          plate="I"
          family="Scala"
          title={t('home.ladder.title', { defaultValue: 'Seven orders of magnitude, and one honest footnote' })}
          lede={t('home.ladder.lede', {
            defaultValue:
              'Memory and compute above come from one formula with stated constants: 10 FLOP per neuron update at 0.1 ms, 10 FLOP and 8 bytes per synapse, 64 bytes per neuron. It is a count, not a benchmark, and it prices a point-neuron model. The human figure is what that model would cost, not what a brain needs.',
          })}
        />
        <p className="k-body" data-rise="">
          <Link to="/adaptive-intelligence/compute" className="k-link">
            {t('home.ladder.link', { defaultValue: 'Change the constants in the calculator' })}
          </Link>
        </p>
      </div>
    </section>
  );
}

function Loop() {
  const { t } = useTranslation('c-rmhtech');
  const steps = [
    {
      id: 'propose',
      n: 'I',
      title: t('home.loop.propose', { defaultValue: 'Propose' }),
      body: t('home.loop.propose.body', {
        defaultValue:
          'From a question, it picks a model, the parameters to vary and the statistics that would count as an answer.',
      }),
      kind: 'neuron' as const,
    },
    {
      id: 'budget',
      n: 'II',
      title: t('home.loop.budget', { defaultValue: 'Size' }),
      body: t('home.loop.budget.body', {
        defaultValue:
          'It chooses an integrator and a time step, then prices the run in memory, FLOP and communication before spending any.',
      }),
      kind: 'gear' as const,
    },
    {
      id: 'run',
      n: 'III',
      title: t('home.loop.run', { defaultValue: 'Run' }),
      body: t('home.loop.run.body', {
        defaultValue: 'It executes with a fixed seed on named hardware and writes spikes and state as it goes.',
      }),
      kind: 'gear' as const,
    },
    {
      id: 'validate',
      n: 'IV',
      title: t('home.loop.validate', { defaultValue: 'Validate' }),
      body: t('home.loop.validate.body', {
        defaultValue:
          'It re-runs at a finer step and a second seed, compares statistics with the reference and reports the distance.',
      }),
      kind: 'card' as const,
    },
  ];
  return (
    <section className="k-sec k-organs" aria-labelledby="loop-h">
      <div className="k-wrap">
        <PlateHead
          id="loop-h"
          plate="II"
          family="Automaton"
          title={t('home.loop.title', { defaultValue: 'The Emulator: a simulation co-scientist' })}
          lede={t('home.loop.lede', {
            defaultValue:
              'It does the bookkeeping that makes a simulation worth believing, and it logs every run to the Ledger. It does not decide what a result means.',
          })}
        />
        <div className="k-organ-grid k-organ-grid--four" data-stagger="">
          {steps.map((s, i) => (
            <Frame as="article" key={s.id} className="k-organ">
              <Specimen kind={s.kind} seed={i + 2} className="k-organ-specimen" draw />
              <p className="k-step-no">{s.n}</p>
              <h3 className="k-heading">{s.title}</h3>
              <p className="k-body">{s.body}</p>
            </Frame>
          ))}
        </div>
        <p className="k-body k-problem-more" data-rise="">
          <Link to="/adaptive-intelligence/emulator" className="k-link">
            {t('home.loop.more', { defaultValue: 'Follow one run end to end' })}
          </Link>
        </p>
      </div>
    </section>
  );
}

function LedgerTeaser() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="k-sec" aria-labelledby="lt-h">
      <div className="k-wrap k-split">
        <div className="k-split-specimen" aria-hidden="true">
          <PunchCard text="seed 2000" className="k-big-specimen" draw />
        </div>
        <div>
          <PlateHead
            id="lt-h"
            plate="III"
            family="Charta"
            title={t('home.ledger.title', { defaultValue: 'A punched card for every run' })}
            lede={t('home.ledger.lede', {
              defaultValue:
                'Model version, parameters, seed, integrator, hardware and the hash of every output. The card above is punched with the bits of a seed: the same bytes the Ledger stores.',
            })}
          />
          <Cta to="/adaptive-intelligence/ledger" variant="line">
            {t('home.ledger.link', { defaultValue: 'Open the Ledger' })}
          </Cta>
        </div>
      </div>
    </section>
  );
}

function SimulationsTeaser() {
  const { t } = useTranslation('c-rmhtech');
  const sims = useSimulations();
  return (
    <section className="k-sec k-teaser" aria-labelledby="teaser-h">
      <div className="k-wrap">
        <PlateHead
          id="teaser-h"
          plate="IV"
          family="Experimenta"
          title={t('home.sims.title', { defaultValue: 'Simulations you can check' })}
          lede={t('home.sims.lede', {
            defaultValue:
              'Five studies on published models, each with its parameters, the numbers it rests on and the ways it can be wrong.',
          })}
        />
        <ol className="k-case-rows" data-stagger="">
          {sims.map((c) => (
            <li key={c.id}>
              <Link
                to="/adaptive-intelligence/simulations/$simulation"
                params={{ simulation: c.id }}
                className="k-case-row"
              >
                <Specimen kind={c.specimen} seed={c.plate.length + 2} className="k-case-row-specimen" />
                <span className="k-case-row-field">{c.field}</span>
                <span className="k-case-row-title">{c.title}</span>
              </Link>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}

export default function HomePage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  return (
    <div ref={ref} className="k-page k-home">
      <Hero />
      <ScaleLadder />
      <LadderNote />
      <Divider />
      <Loop />
      <LedgerTeaser />
      <Divider />
      <SimulationsTeaser />
      <ClosingBand
        line={t('home.close.line', {
          defaultValue: 'A brain on a computer is a claim. A Ledger entry is how it gets checked.',
        })}
        body={t('home.close.body', {
          defaultValue:
            'Request early access to the Emulator, or write to us about the simulation you would run first.',
        })}
      >
        <Cta to="/adaptive-intelligence/contact">{t('request-access', { defaultValue: 'Request access' })}</Cta>
        <Cta to="/adaptive-intelligence/open-problems" variant="line">
          {t('home.close.open', { defaultValue: 'What is still unknown' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
