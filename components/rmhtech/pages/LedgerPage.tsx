/**
 * The Ledger: a pinned anatomy of one simulation-run entry (model, environment,
 * parameters, outputs, chain) where the entry's rows light up as the scroll
 * reaches them; the four guarantees; what it does not do; what a re-run reports.
 */
import { useTranslation } from 'react-i18next';
import { Flip3D, Genie } from '@/components/venture-fx';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Frame, Gear, PunchCard, Specimen } from '../ornament/Specimens';
import { PinnedScene } from '../motion/PinnedScene';
import type { SceneBuild } from '../motion/PinnedScene';
import { usePageMotion } from '../motion/usePageMotion';

/** The entry the scene dissects. Code, so not translated; `part` ties each row to a step. */
const ENTRY: { k: string; v: string; part: 'head' | 'inputs' | 'env' | 'params' | 'outputs' | 'chain' }[] = [
  { k: 'entry', v: '7f3a…c21    run brunel-g5', part: 'head' },
  { k: 'parent', v: '52be…09d', part: 'chain' },
  { k: 'image', v: 'sim@sha256:4c1e…a7f', part: 'env' },
  { k: 'code', v: 'emulator@3b9e…d40', part: 'env' },
  { k: 'hw', v: 'cpu x86_64 · 1 rank · fp64', part: 'env' },
  { k: 'model', v: 'lif@4e1a…0c7  net.json sha256:9d0b…e41', part: 'inputs' },
  { k: 'param', v: 'g = 5   eta = 2   J = 0.1 mV', part: 'params' },
  { k: 'int', v: 'expEuler  dt = 0.1 ms  delay = 15', part: 'params' },
  { k: 'seed', v: '2000', part: 'params' },
  { k: 'output', v: 'spikes.bin  sha256:51d0…b9e', part: 'outputs' },
  { k: 'run', v: '41.2 s · 1 core · 0.13 GB', part: 'outputs' },
  { k: 'id', v: 'H(parent ‖ body) = 7f3a…c21', part: 'chain' },
];

const ORDER = ['inputs', 'env', 'params', 'outputs', 'chain'] as const;

function EntryCard() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <Frame as="figure" className="k-entry">
      <figcaption className="k-entry-cap">
        {t('ledger.entry.caption', {
          defaultValue: 'An illustrative Ledger entry for one run (hashes shortened and invented)',
        })}
      </figcaption>
      <pre className="k-mono k-entry-pre">
        {ENTRY.map((row, i) => (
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

function buildAnatomy({ tl, root }: SceneBuild) {
  const rows = Array.from(root.querySelectorAll<HTMLElement>('.k-entry-row'));
  if (!rows.length) return;
  ORDER.forEach((part, i) => {
    const on = rows.filter((r) => r.dataset.part === part || r.dataset.part === 'head');
    const off = rows.filter((r) => !on.includes(r));
    tl.to(off, { opacity: 0.28, duration: 0.25 }, i - 0.25).to(on, { opacity: 1, duration: 0.25 }, i - 0.25);
  });
}

function Anatomy() {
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
      label={t('ledger.anatomy.label', { defaultValue: 'The anatomy of an entry' })}
      stage={<EntryCard />}
      onBuild={buildAnatomy}
      steps={[
        {
          id: 'ledger-inputs',
          content: step(
            'I',
            t('ledger.anatomy.inputs.title', { defaultValue: 'The model, by what it contains' }),
            t('ledger.anatomy.inputs.body', {
              defaultValue:
                'The network definition (every neuron, every connection) is named by the SHA-256 of its bytes, not by a file name. Two networks with the same name and different wiring can never be confused, and the same network under two names is stored once.',
            }),
          ),
        },
        {
          id: 'ledger-env',
          content: step(
            'II',
            t('ledger.anatomy.env.title', { defaultValue: 'The environment and the hardware' }),
            t('ledger.anatomy.env.body', {
              defaultValue:
                'The simulator image by digest, the code by commit, and the hardware the run used: processor, number of ranks, floating-point precision. A tag such as “latest” can be moved; a digest cannot, and the same code on a different machine can give different bits.',
            }),
          ),
        },
        {
          id: 'ledger-params',
          content: step(
            'III',
            t('ledger.anatomy.params.title', { defaultValue: 'Parameters, integrator, step and seed' }),
            t('ledger.anatomy.params.body', {
              defaultValue:
                'Every parameter, including defaults nobody typed, the integrator, the time step and the random seeds. A simulation that will not reproduce usually differs in a value somebody did not know they had chosen.',
            }),
          ),
        },
        {
          id: 'ledger-outputs',
          content: step(
            'IV',
            t('ledger.anatomy.outputs.title', { defaultValue: 'Outputs, hashed as they are written' }),
            t('ledger.anatomy.outputs.body', {
              defaultValue:
                'Spike trains and state are hashed as they are written, with the wall-clock time and the memory the run used.',
            }),
          ),
        },
        {
          id: 'ledger-chain',
          content: step(
            'V',
            t('ledger.anatomy.chain.title', { defaultValue: 'A chain, so edits show' }),
            t('ledger.anatomy.chain.body', {
              defaultValue:
                'An entry’s identifier is the hash of its body and of the entry before it. Altering any past entry changes every identifier after it, so an edit after the fact is visible to anyone holding a later one.',
            }),
          ),
        },
      ]}
    />
  );
}

function Guarantees() {
  const { t } = useTranslation('c-rmhtech');
  const items = [
    {
      id: 'addressed',
      title: t('ledger.g.addressed.title', { defaultValue: 'Content-addressed' }),
      body: t('ledger.g.addressed.body', {
        defaultValue:
          'Networks and outputs are found by what they are, so a moved or renamed file is still the same file.',
      }),
    },
    {
      id: 'pinned',
      title: t('ledger.g.pinned.title', { defaultValue: 'Pinned' }),
      body: t('ledger.g.pinned.body', {
        defaultValue:
          'Software and hardware are recorded by digest and description, never by a name that can be re-pointed.',
      }),
    },
    {
      id: 'chained',
      title: t('ledger.g.chained.title', { defaultValue: 'Chained' }),
      body: t('ledger.g.chained.body', {
        defaultValue: 'Entries are append-only and hash-linked, so the history cannot be rewritten quietly.',
      }),
    },
    {
      id: 'rerunnable',
      title: t('ledger.g.rerunnable.title', { defaultValue: 'Re-runnable' }),
      body: t('ledger.g.rerunnable.body', {
        defaultValue:
          'Any entry can be executed again and its outputs compared, hash by hash, with the ones it recorded, or statistic by statistic where bit-exactness is not possible.',
      }),
    },
  ];
  return (
    <section className="k-sec" aria-labelledby="guarantees-h">
      <div className="k-wrap">
        <PlateHead
          id="guarantees-h"
          plate="I"
          family="Quattuor"
          title={t('ledger.g.title', { defaultValue: 'Four guarantees' })}
        />
        <Genie>
        <div className="k-guarantees">
          {items.map((g, i) => (
            <div key={g.id} className="k-guarantee">
              <Gear teeth={12 + i * 6} spokes={4 + i} className="k-guarantee-specimen" draw />
              <h3 className="k-heading">{g.title}</h3>
              <p className="k-body">{g.body}</p>
            </div>
          ))}
        </div>
        </Genie>
      </div>
    </section>
  );
}

function Limits() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="k-sec" aria-labelledby="limits-h">
      <div className="k-wrap k-split">
        <div className="k-split-specimen" aria-hidden="true">
          <Specimen kind="neuron" seed={14} className="k-big-specimen" draw />
        </div>
        <div>
          <PlateHead
            id="limits-h"
            plate="II"
            family="Limites"
            title={t('ledger.limits.title', { defaultValue: 'What the Ledger does not do' })}
          />
          <ul className="k-limits" data-stagger="">
            <li>
              <strong>
                {t('ledger.limits.wrong.title', { defaultValue: 'It does not make a wrong model right.' })}
              </strong>{' '}
              {t('ledger.limits.wrong.body', {
                defaultValue: 'It makes a wrong model checkable, which is how wrong models get found.',
              })}
            </li>
            <li>
              <strong>{t('ledger.limits.nondet.title', { defaultValue: 'It does not hide nondeterminism.' })}</strong>{' '}
              {t('ledger.limits.nondet.body', {
                defaultValue:
                  'Parallel floating-point sums depend on the order of addition, so the same run on a different number of ranks can give different bits. Such runs declare that they are reproducible in statistics, not bytes, and a re-run is judged against the statistics they name.',
              })}
            </li>
            <li>
              <strong>{t('ledger.limits.chaos.title', { defaultValue: 'It cannot make chaos repeatable.' })}</strong>{' '}
              {t('ledger.limits.chaos.body', {
                defaultValue:
                  'Spiking networks are sensitive to tiny differences: a one-bit change can move individual spikes while leaving rates and irregularity the same. The Ledger records which of the two a re-run reproduced.',
              })}
            </li>
            <li>
              <strong>{t('ledger.limits.licence.title', { defaultValue: 'It does not copy what it may not.' })}</strong>{' '}
              {t('ledger.limits.licence.body', {
                defaultValue:
                  'Connectome data are recorded by checksum, version and source. Where a licence forbids copying, the Ledger records where it came from instead of storing it.',
              })}
            </li>
          </ul>
        </div>
      </div>
    </section>
  );
}

function Rerun() {
  const { t } = useTranslation('c-rmhtech');
  const rows = [
    {
      id: 'bytes',
      title: t('ledger.rerun.bytes.title', { defaultValue: 'Same bytes' }),
      body: t('ledger.rerun.bytes.body', {
        defaultValue:
          'Same image, same hardware class, same seed: every output hash matches. This is the strongest result and the usual one for single-threaded runs.',
      }),
    },
    {
      id: 'stats',
      title: t('ledger.rerun.stats.title', { defaultValue: 'Same statistics' }),
      body: t('ledger.rerun.stats.body', {
        defaultValue:
          'Bits differ, but the statistics named in the entry (rates, irregularity, correlations) agree within the stated tolerance. The re-run says which.',
      }),
    },
    {
      id: 'moved',
      title: t('ledger.rerun.moved.title', { defaultValue: 'A step that moved' }),
      body: t('ledger.rerun.moved.body', {
        defaultValue:
          'A difference is traced to the first entry in the chain whose output changed, and reported with the size of the change.',
      }),
    },
  ];
  return (
    <section className="k-sec" aria-labelledby="rerun-h">
      <div className="k-wrap">
        <PlateHead
          id="rerun-h"
          plate="III"
          family="Iteratio"
          title={t('ledger.rerun.title', { defaultValue: 'What a re-run reports' })}
          lede={t('ledger.rerun.lede', {
            defaultValue: 'Three outcomes, never a bare pass or fail. Which one you get is part of the record.',
          })}
        />
        <div className="k-formats" data-stagger="">
          {rows.map((r, i) => (
            <Flip3D
              key={r.id}
              trigger="hover"
              label={r.title}
              className="k-fx-flip"
              front={
                <Frame as="article" className="k-format">
                  <PunchCard text={r.id + i} className="k-format-specimen" />
                  <h3 className="k-heading">{r.title}</h3>
                </Frame>
              }
              back={
                <Frame as="article" className="k-format">
                  <h3 className="k-heading">{r.title}</h3>
                  <p className="k-body">{r.body}</p>
                </Frame>
              }
            />
          ))}
        </div>
      </div>
    </section>
  );
}

export default function LedgerPage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="VI"
        family="Tabularium"
        title={t('ledger.hero.title', { defaultValue: 'The Ledger' })}
        line={t('ledger.hero.line', {
          defaultValue:
            'An append-only record of every simulation run: model version, parameters, seed, integrator, hardware and the hash of every output. Every figure points back to the entry that made it.',
        })}
        specimen={<PunchCard text="Ledger" className="k-phero-svg" />}
      >
        <Cta simId="brunel-2000">{t('ledger.hero.run', { defaultValue: 'See a recorded run' })}</Cta>
      </PageHero>
      <Anatomy />
      <Divider />
      <Guarantees />
      <Limits />
      <Divider />
      <Rerun />
      <ClosingBand
        line={t('ledger.close.line', {
          defaultValue: 'Recorded is not the same as right. It is how right gets checked.',
        })}
      >
        <Cta to="/adaptive-intelligence/method">
          {t('ledger.close.method', { defaultValue: 'What “matches” means' })}
        </Cta>
        <Cta to="/adaptive-intelligence/contact" variant="line">
          {t('request-access', { defaultValue: 'Request access' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
