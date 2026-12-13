/**
 * /adaptive-intelligence/fly: the FlyWire connectome (v783) run as Shiu et al.'s leaky integrate-and-fire network in a
 * worker, moving a small body in an arena (components/rmhtech/fly/). The page is composed from the kit: the launch line
 * with Start, the simulator on the stage, the line between connectome and controller, what each stimulus reaches, how
 * fast it runs, the sources as ruled rows and the closing call. Nothing is downloaded until Start is pressed.
 */
import { useRef } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { FLY_DATASET } from '@/lib/adaptive-intelligence/fly/dataset';
import { SHIU_PARAMS } from '@/lib/adaptive-intelligence/fly/params';
import { AiPage } from '../Shell';
import { Band, Chevron, Cta, Hero, RowInner, Rows, SectionHead, Stats, Tile, Tiles } from '../kit';
import { useStill } from '../motion/prefers';
import { Simulator } from '../fly/Simulator';
import type { SimulatorHandle } from '../fly/Simulator';
import './fly.css';

type Source = { key: string; title: string; meta: string; href: string };

/** One stimulus: the neurons it drives, the neurons read for its behaviour, the papers. */
function Reach({ title, driven, read, cite }: { title: string; driven: string; read: string; cite: string }) {
  const { t } = useTranslation('c-rmhtech');
  return (
    <Tile span={6} tone="stage" title={title}>
      <dl className="fly-io">
        <dt>{t('fly.reach.driven', { defaultValue: 'Driven' })}</dt>
        <dd>{driven}</dd>
        <dt>{t('fly.reach.read', { defaultValue: 'Read' })}</dt>
        <dd>{read}</dd>
      </dl>
      <p className="fly-cite">{cite}</p>
    </Tile>
  );
}

export default function FlyPage() {
  const { t } = useTranslation('c-rmhtech');
  const lf = useLocaleFormat();
  const still = useStill();
  const sim = useRef<SimulatorHandle>(null);
  const simBand = useRef<HTMLDivElement>(null);

  const start = () => {
    sim.current?.start();
    simBand.current?.scrollIntoView({ behavior: still ? 'auto' : 'smooth', block: 'start' });
  };

  const mb = (bytes: number) => lf.number(bytes / 1e6, { maximumFractionDigits: 1 });
  const neurons = lf.number(FLY_DATASET.neurons);
  const edges = lf.number(FLY_DATASET.edges);
  const synapses = lf.number(FLY_DATASET.synapses / 1e6, { maximumFractionDigits: 1 });
  const allPairs = lf.number(FLY_DATASET.allPairs);

  const sources: Source[] = [
    {
      key: 'zenodo-conn',
      title: t('fly.src.conn', { defaultValue: 'FlyWire connectivity, version 783' }),
      meta: t('fly.src.conn-meta', { defaultValue: 'Zenodo 10676866, CC BY 4.0' }),
      href: 'https://zenodo.org/records/10676866',
    },
    {
      key: 'zenodo-ann',
      title: t('fly.src.ann', { defaultValue: 'FlyWire neuron annotations, version 3.2.0' }),
      meta: t('fly.src.ann-meta', { defaultValue: 'Zenodo 23037340, CC BY 4.0' }),
      href: 'https://zenodo.org/records/23037340',
    },
    {
      key: 'dorkenwald',
      title: t('fly.src.dorkenwald', { defaultValue: 'Neuronal wiring diagram of an adult brain' }),
      meta: t('fly.src.dorkenwald-meta', { defaultValue: 'Dorkenwald et al., Nature 2024' }),
      href: 'https://doi.org/10.1038/s41586-024-07558-y',
    },
    {
      key: 'schlegel',
      title: t('fly.src.schlegel', {
        defaultValue: 'Whole-brain annotation and multi-connectome cell typing of Drosophila',
      }),
      meta: t('fly.src.schlegel-meta', { defaultValue: 'Schlegel et al., Nature 2024' }),
      href: 'https://doi.org/10.1038/s41586-024-07686-5',
    },
    {
      key: 'shiu',
      title: t('fly.src.shiu', {
        defaultValue: 'A Drosophila computational brain model reveals sensorimotor processing',
      }),
      meta: t('fly.src.shiu-meta', { defaultValue: 'Shiu et al., Nature 2024' }),
      href: 'https://doi.org/10.1038/s41586-024-07763-9',
    },
    {
      key: 'shiu-code',
      title: t('fly.src.shiu-code', { defaultValue: 'The model’s code, in Brian2' }),
      meta: t('fly.src.shiu-code-meta', { defaultValue: 'philshiu/Drosophila_brain_model, MIT' }),
      href: 'https://github.com/philshiu/Drosophila_brain_model',
    },
    {
      key: 'hampel',
      title: t('fly.src.hampel', { defaultValue: 'A neural command circuit for grooming movement control' }),
      meta: t('fly.src.hampel-meta', { defaultValue: 'Hampel et al., eLife 2015' }),
      href: 'https://doi.org/10.7554/eLife.08758',
    },
    {
      key: 'vonreyn',
      title: t('fly.src.vonreyn', { defaultValue: 'A spike-timing mechanism for action selection' }),
      meta: t('fly.src.vonreyn-meta', { defaultValue: 'von Reyn et al., Nature Neuroscience 2014' }),
      href: 'https://doi.org/10.1038/nn.3741',
    },
    {
      key: 'ache',
      title: t('fly.src.ache', {
        defaultValue: 'Neural basis for looming size and velocity encoding in the Drosophila giant fiber escape pathway',
      }),
      meta: t('fly.src.ache-meta', { defaultValue: 'Ache et al., Current Biology 2019' }),
      href: 'https://doi.org/10.1016/j.cub.2019.01.079',
    },
    {
      key: 'bidaye2020',
      title: t('fly.src.bidaye2020', {
        defaultValue: 'Two brain pathways initiate distinct forward walking programs in Drosophila',
      }),
      meta: t('fly.src.bidaye2020-meta', { defaultValue: 'Bidaye et al., Neuron 2020' }),
      href: 'https://doi.org/10.1016/j.neuron.2020.07.032',
    },
    {
      key: 'rayshubskiy',
      title: t('fly.src.rayshubskiy', { defaultValue: 'Neural circuit mechanisms for steering control in walking Drosophila' }),
      meta: t('fly.src.rayshubskiy-meta', { defaultValue: 'Rayshubskiy et al., bioRxiv 2020' }),
      href: 'https://doi.org/10.1101/2020.04.04.024703',
    },
    {
      key: 'bidaye2014',
      title: t('fly.src.bidaye2014', { defaultValue: 'Neuronal control of Drosophila walking direction' }),
      meta: t('fly.src.bidaye2014-meta', { defaultValue: 'Bidaye et al., Science 2014' }),
      href: 'https://doi.org/10.1126/science.1249964',
    },
  ];

  return (
    <AiPage id="fly" ground="screen">
      <Band ground="screen" width="wide" className="fly-hero" labelledBy="ai-h1">
        <Hero
          eyebrow={t('fly.hero.eyebrow', { defaultValue: 'FlyWire connectome, version 783' })}
          title={t('fly.hero.name', { defaultValue: 'Fly brain.' })}
          turn={t('fly.hero.turn', { defaultValue: 'Spiking in your browser.' })}
          lede={t('fly.hero.lede', {
            defaultValue:
              'The wiring of an adult fruit fly’s brain, mapped synapse by synapse by the FlyWire project, run here as a network of leaky integrate-and-fire neurons. Its descending neurons move a simple body that walks, feeds at sugar, grooms when its antennae are touched and takes off when a shadow looms.',
          })}
          actions={
            <>
              {/* ui-handrolled-ok: the keynote scheme's blue pill; it starts the simulator, so it is a button and not a link */}
              <button type="button" className="ai-btn" onClick={start}>
                {t('fly.start', { defaultValue: 'Start' })}
              </button>
              <a href="#fly-split-h" className="ai-btn ai-btn--ghost">
                {t('fly.hero.how', { defaultValue: 'How it works' })}
              </a>
            </>
          }
          meta={t('fly.hero.meta', {
            defaultValue: '{{size}} MB of connectome, downloaded when you start.',
            size: mb(FLY_DATASET.bytes),
          })}
        />
      </Band>

      <Band ground="screen" width="wide" labelledBy="fly-sim-h" tight>
        <SectionHead
          id="fly-sim-h"
          eyebrow={t('fly.sim.eyebrow', { defaultValue: 'Simulator' })}
          title={t('fly.sim.title', { defaultValue: 'A brain in an arena' })}
          lede={t('fly.sim.lede', {
            defaultValue:
              'Each spike comes from the connectome. The body under it is a small controller we wrote, and the next section says where one ends and the other starts.',
          })}
        />
        <div ref={simBand}>
          <Simulator ref={sim} />
        </div>
      </Band>

      <Band ground="screen" width="wide" labelledBy="fly-split-h">
        <SectionHead
          id="fly-split-h"
          eyebrow={t('fly.split.eyebrow', { defaultValue: 'Two parts' })}
          title={t('fly.split.title', { defaultValue: 'The connectome' })}
          turn={t('fly.split.turn', { defaultValue: 'and the controller.' })}
        />
        <Tiles>
          <Tile
            span={6}
            tone="stage"
            eyebrow={t('fly.split.conn.eyebrow', { defaultValue: 'From FlyWire and Shiu et al.' })}
            title={t('fly.split.conn.title', { defaultValue: 'The brain' })}
            body={
              <>
                <p>
                  {t('fly.split.conn.p1', {
                    defaultValue:
                      '{{neurons}} neurons and the {{edges}} connections of five synapses or more between them, {{synapses}} million synapses in all, from FlyWire version 783.',
                    neurons,
                    edges,
                    synapses,
                  })}
                </p>
                <p>
                  {t('fly.split.conn.p2', {
                    defaultValue:
                      'Each neuron is a leaky integrate-and-fire unit with Shiu et al.’s values. It rests and resets at {{rest}} mV and fires at {{th}} mV, with a membrane time constant of {{tm}} ms, a synaptic time constant of {{ts}} ms, {{rf}} ms refractory and {{dl}} ms of delay. Each synapse adds {{w}} mV.',
                    rest: lf.number(SHIU_PARAMS.vRest),
                    th: lf.number(SHIU_PARAMS.vThreshold),
                    tm: lf.number(SHIU_PARAMS.tauM),
                    ts: lf.number(SHIU_PARAMS.tauSyn),
                    rf: lf.number(SHIU_PARAMS.refractory),
                    dl: lf.number(SHIU_PARAMS.delay),
                    w: lf.number(SHIU_PARAMS.wSyn),
                  })}
                </p>
                <p>
                  {t('fly.split.conn.p3', {
                    defaultValue:
                      'A neuron whose synapses are mostly predicted to release GABA or glutamate inhibits; the rest excite. Stimuli arrive as random spike trains on the sensory neurons Shiu et al. used, and behaviour is read from named descending and motor neurons.',
                  })}
                </p>
              </>
            }
          />
          <Tile
            span={6}
            tone="stage"
            eyebrow={t('fly.split.ctrl.eyebrow', { defaultValue: 'Written by us' })}
            title={t('fly.split.ctrl.title', { defaultValue: 'The body' })}
            body={
              <>
                <p>
                  {t('fly.split.ctrl.p1', {
                    defaultValue:
                      'Everything below the neck is a stated controller. There is no ventral nerve cord and no muscle. Fixed rules turn the rates of named neurons into movement.',
                  })}
                </p>
                <ul className="fly-cells">
                  <li>
                    {t('fly.split.ctrl.walk', {
                      defaultValue: 'P9 sets forward speed, and MDN walking backward.',
                    })}
                  </li>
                  <li>
                    {t('fly.split.ctrl.turn', {
                      defaultValue: 'DNa01 and DNa02 turn the fly toward their own side.',
                    })}
                  </li>
                  <li>
                    {t('fly.split.ctrl.feed', { defaultValue: 'MN9 extends the proboscis and the fly drinks.' })}
                  </li>
                  <li>
                    {t('fly.split.ctrl.groom', {
                      defaultValue: 'aDN1, aBN1 and aDN2 bring the front legs up to the head.',
                    })}
                  </li>
                  <li>{t('fly.split.ctrl.jump', { defaultValue: 'One giant fiber spike makes it take off.' })}</li>
                </ul>
                <p>
                  {t('fly.split.ctrl.p2', {
                    defaultValue:
                      'The legs follow a tripod gait. The drive into P9 that starts walking, and its split between left and right that steers toward sugar, also come from the controller, since a brain with no hunger or goal has no reason of its own to walk.',
                  })}
                </p>
              </>
            }
          />
        </Tiles>
        <p className="fly-note fly-dropped">
          {t('fly.split.threshold', {
            defaultValue:
              'Shiu et al. ran all {{all}} connected pairs. We keep connections of five synapses or more, the threshold FlyWire’s own paper uses, so the download is {{size}} MB and the network runs faster. Our transmitter vote gives the same sign as theirs for 96.2% of neurons and 99.1% of synapses.',
            all: allPairs,
            size: mb(FLY_DATASET.bytes),
          })}
        </p>
      </Band>

      <Band ground="screen" width="wide" labelledBy="fly-stim-h">
        <SectionHead
          id="fly-stim-h"
          eyebrow={t('fly.stim-sec.eyebrow', { defaultValue: 'Stimuli' })}
          title={t('fly.stim-sec.title', { defaultValue: 'What each stimulus reaches' })}
        />
        <Tiles>
          <Reach
            title={t('fly.reach.sugar.title', { defaultValue: 'Sugar' })}
            driven={t('fly.reach.sugar.in', {
              defaultValue:
                '20 sugar-sensing gustatory receptor neurons of the labellum at {{rate}} Hz, the 20 of Shiu et al.’s 21 that are in version 783.',
              rate: lf.number(100),
            })}
            read={t('fly.reach.sugar.out', {
              defaultValue: 'MN9, the motor neuron that extends the proboscis (cell type CB0701).',
            })}
            cite={t('fly.reach.sugar.cite', { defaultValue: 'Shiu et al. 2024' })}
          />
          <Reach
            title={t('fly.reach.touch.title', { defaultValue: 'Touch' })}
            driven={t('fly.reach.touch.in', {
              defaultValue:
                '145 Johnston’s organ neurons of the CE, F and D groups in the antenna at {{rate}} Hz, the 145 of Shiu et al.’s 146 that are in version 783.',
              rate: lf.number(150),
            })}
            read={t('fly.reach.touch.out', {
              defaultValue: 'The antennal grooming neurons aBN1 (SAD093), aDN1 (DNg62) and aDN2 (DNge078).',
            })}
            cite={t('fly.reach.touch.cite', { defaultValue: 'Hampel et al. 2015, Shiu et al. 2024' })}
          />
          <Reach
            title={t('fly.reach.loom.title', { defaultValue: 'Shadow' })}
            driven={t('fly.reach.loom.in', {
              defaultValue:
                'The looming detectors LC4 and LPLC2 on both sides, 314 visual projection neurons, rising to {{rate}} Hz over a second. We chose this stimulus and its rate.',
              rate: lf.number(150),
            })}
            read={t('fly.reach.loom.out', { defaultValue: 'The giant fiber, DNp01, whose spike starts a takeoff.' })}
            cite={t('fly.reach.loom.cite', { defaultValue: 'von Reyn et al. 2014, Ache et al. 2019' })}
          />
          <Reach
            title={t('fly.reach.walk.title', { defaultValue: 'Walking' })}
            driven={t('fly.reach.walk.in', {
              defaultValue:
                'The forward-walking neuron P9 (DNp09) at {{rate}} Hz on each side, shifted toward the side the sugar is on, up to {{max}} Hz.',
              rate: lf.number(80),
              max: lf.number(152),
            })}
            read={t('fly.reach.walk.out', {
              defaultValue:
                'The steering neurons DNa01 and DNa02, read for turning, and MDN, read for walking backward.',
            })}
            cite={t('fly.reach.walk.cite', {
              defaultValue: 'Bidaye et al. 2020, Rayshubskiy et al. 2020, Bidaye et al. 2014',
            })}
          />
        </Tiles>
        <p className="fly-note fly-dropped">
          {t('fly.reach.dropped', {
            defaultValue:
              'oDN1, the second forward-walking neuron in Bidaye et al. 2020, has no label in the FlyWire annotations, so it is neither driven nor read.',
          })}
        </p>
      </Band>

      <Band ground="screen" width="wide" labelledBy="fly-speed-h">
        <SectionHead
          id="fly-speed-h"
          eyebrow={t('fly.speed-sec.eyebrow', { defaultValue: 'Cost' })}
          title={t('fly.speed-sec.title', { defaultValue: 'How fast it runs here' })}
          lede={t('fly.speed-sec.lede', {
            defaultValue:
              'Brain seconds per wall-clock second, measured in Node 22 on a four-core test server with nothing drawn. The time step is {{dt}} ms, the default of Brian2, the simulator Shiu et al. wrote their model in.',
            dt: lf.number(SHIU_PARAMS.dt),
          })}
        />
        <Stats
          label={t('fly.speed-sec.label', { defaultValue: 'Measured speeds' })}
          items={[
            {
              key: 'sugar',
              value: `${lf.number(3.4)}×`,
              label: t('fly.speed.sugar', { defaultValue: 'Sugar at 100 Hz' }),
              note: t('fly.speed.sugar-note', { defaultValue: 'About 350 neurons fire.' }),
            },
            {
              key: 'touch',
              value: `${lf.number(1.1)}×`,
              label: t('fly.speed.touch', { defaultValue: 'Touch at 150 Hz' }),
            },
            {
              key: 'loom',
              value: `${lf.number(0.5)}×`,
              label: t('fly.speed.loom', { defaultValue: 'Shadow at 100 Hz' }),
              note: t('fly.speed.loom-note', {
                defaultValue: 'The slowest case. The giant fiber fires at about 200 Hz.',
              }),
            },
            {
              key: 'size',
              value: `${mb(FLY_DATASET.bytes)} MB`,
              label: t('fly.speed.size', { defaultValue: 'Download' }),
              note: t('fly.speed.size-note', {
                defaultValue: 'With every pair it would be {{full}} MB.',
                full: mb(21_475_992),
              }),
            },
          ]}
        />
      </Band>

      <Band ground="screen" width="wide" labelledBy="fly-src-h">
        <SectionHead
          id="fly-src-h"
          eyebrow={t('fly.src.eyebrow', { defaultValue: 'Sources' })}
          title={t('fly.src.title', { defaultValue: 'Data, model and papers' })}
          lede={t('fly.src.lede', {
            defaultValue:
              'FlyWire data under CC BY 4.0. Cite Dorkenwald et al. 2024 and Schlegel et al. 2024 for the connectome and its annotations, and Shiu et al. 2024 for the model.',
          })}
        />
        <Rows label={t('fly.src.label', { defaultValue: 'Sources' })}>
          {sources.map((s) => (
            <li key={s.key} data-rise="">
              <a className="ai-row" href={s.href} rel="noopener noreferrer" target="_blank">
                <RowInner title={s.title} meta={s.meta} />
              </a>
            </li>
          ))}
        </Rows>
      </Band>

      <Band ground="screen" width="base" labelledBy="fly-close-h">
        <Cta
          id="fly-close-h"
          title={t('fly.close.title', { defaultValue: 'One fly, one arena.' })}
          turn={t('fly.close.turn', { defaultValue: 'The lab runs the rest.' })}
          body={t('fly.close.body', {
            defaultValue: 'Build smaller networks in the Brain lab, or read the models each simulation rests on.',
          })}
          actions={
            <>
              <Link to="/adaptive-intelligence/lab" className="ai-btn">
                {t('fly.close.lab', { defaultValue: 'Open the lab' })}
              </Link>
              <Link to="/adaptive-intelligence/models" className="ai-more">
                {t('fly.close.models', { defaultValue: 'See the models' })}
                <Chevron />
              </Link>
            </>
          }
        />
      </Band>
    </AiPage>
  );
}
