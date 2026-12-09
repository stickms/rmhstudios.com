/**
 * Open problems: six unsolved problems on a cyanotype, each with what would count as solved, then the annotated
 * bibliography the site rests on. Whole-brain emulation of a human has not been achieved, and the page says so first.
 * Choosing a numeral sets the works that bear on that problem first and quietens the rest; without script the list is
 * complete in its own order.
 */
import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from '@tanstack/react-router';
import { AiPage } from '../Shell';
import { PlateFigure, SpikeRule } from '../SpikeRule';
import { RefList } from '../Refs';
import { REFERENCES, REF_IDS } from '../references';
import type { RefId } from '../references';
import { motionStill } from '@/lib/appearance/prefs';
import { prefersReducedMotion } from '../motion/prefers';
import './open-problems.css';

function useReferenceNotes(): Record<RefId, string> {
  const { t } = useTranslation('c-rmhtech');
  return {
    'hodgkin-huxley-1952': t('ref.hh', {
      defaultValue: 'The conductance-based equations behind the Hodgkin–Huxley model page and the step-size study.',
    }),
    'izhikevich-2003': t('ref.izh', {
      defaultValue: 'The two-variable model and the parameter sets shown on its page.',
    }),
    'brunel-2000': t('ref.brunel', { defaultValue: 'The balanced network, its regimes and its parameters.' }),
    'potjans-diesmann-2014': t('ref.pd', {
      defaultValue: 'The layered microcircuit: 77,169 neurons, eight populations.',
    }),
    'markram-2015': t('ref.markram', {
      defaultValue:
        'A detailed reconstruction of neocortical microcircuitry, and an example of how many parameters were still estimated.',
    }),
    'white-1986': t('ref.white', { defaultValue: 'The 302-neuron wiring diagram of the nematode.' }),
    'dorkenwald-2024': t('ref.flywire', { defaultValue: 'The FlyWire wiring diagram of an adult fly brain.' }),
    'azevedo-2009': t('ref.azevedo', { defaultValue: 'The count of about 86 billion neurons in the human brain.' }),
    'furber-2014': t('ref.spinnaker', { defaultValue: 'The SpiNNaker neuromorphic machine.' }),
    'merolla-2014': t('ref.truenorth', { defaultValue: 'The TrueNorth chip: one million spiking neurons.' }),
    'davies-2018': t('ref.loihi', { defaultValue: 'The Loihi chip and its on-chip learning.' }),
    'stimberg-2019': t('ref.brian', {
      defaultValue: 'Brian 2, a Python simulator whose equations are written as equations.',
    }),
    'gewaltig-2007': t('ref.nest', { defaultValue: 'NEST, the simulator used for large spiking networks.' }),
    'sandberg-bostrom-2008': t('ref.wbe', {
      defaultValue: 'The roadmap for whole brain emulation and the capabilities it would need.',
    }),
  };
}

export default function OpenProblemsPage() {
  const { t } = useTranslation('c-rmhtech');
  const notes = useReferenceNotes();
  const [sel, setSel] = useState<number | null>(null);
  const bib = useRef<HTMLDivElement>(null);
  const rects = useRef<Map<string, DOMRect>>(new Map());

  const problems = [
    {
      id: 'wiring',
      title: t('open.wiring.title', { defaultValue: 'Wiring is not a model' }),
      body: t('open.wiring.body', {
        defaultValue:
          'A connectome says which neurons connect, not how strongly, with which sign, on which timescale or with what plasticity. Two animals with identical wiring can differ in all of these, and simulation cannot recover them from the graph alone.',
      }),
      solved: t('open.wiring.solved', {
        defaultValue:
          'One animal’s wiring published with the sign and strength of each connection, and a model built from it that predicts a measurement it was not fitted to.',
      }),
    },
    {
      id: 'param',
      title: t('open.param.title', { defaultValue: 'Parameters are underdetermined' }),
      body: t('open.param.body', {
        defaultValue:
          'Many different parameter sets give the same firing statistics. A fit to the data that exist does not identify the model, so predictions from it carry a spread that is rarely reported.',
      }),
      solved: t('open.param.solved', {
        defaultValue:
          'A fit that reports every parameter set consistent with the data, not one point, and predictions that carry that spread.',
      }),
    },
    {
      id: 'scale',
      title: t('open.scale.title', { defaultValue: 'The right level of detail is unknown' }),
      body: t('open.scale.body', {
        defaultValue:
          'Point neurons, compartments, ion channels, molecules: which differences change behaviour is itself the question. The roadmap literature lists the levels and does not settle which is enough.',
      }),
      solved: t('open.scale.solved', {
        defaultValue:
          'For one named behaviour, the coarsest level at which a simulation still gets it right, shown by a finer level that changes nothing more.',
      }),
    },
    {
      id: 'valid',
      title: t('open.valid.title', { defaultValue: 'No agreed test of equivalence' }),
      body: t('open.valid.body', {
        defaultValue:
          'For a small network “matches” can be defined by statistics. For a whole nervous system there is no agreed behavioural or physiological standard against which an emulation could be called faithful.',
      }),
      solved: t('open.valid.solved', {
        defaultValue:
          'A written standard, accepted by people who disagree, naming which measurements an emulation must reproduce and to what tolerance.',
      }),
    },
    {
      id: 'cost',
      title: t('open.cost.title', { defaultValue: 'Compute and memory at the top of the ladder' }),
      body: t('open.cost.body', {
        defaultValue:
          'Even the point-neuron count for a human brain is a large supercomputing problem, and it prices a model that is certainly too simple. Detailed models cost orders of magnitude more per neuron.',
      }),
      solved: t('open.cost.solved', {
        defaultValue:
          'A full-scale run at a stated level of detail, with its hours and energy published and its output checked against the smaller runs.',
      }),
    },
    {
      id: 'wbe',
      title: t('open.wbe.title', { defaultValue: 'Whole-brain emulation of a human has not been achieved' }),
      body: t('open.wbe.body', {
        defaultValue:
          'No human wiring diagram exists, and nothing on this site approaches one. The largest complete wiring diagram of an adult brain that we cite is that of a fly, and a simulation of it still needs the strengths and dynamics it does not contain.',
      }),
      solved: t('open.wbe.solved', {
        defaultValue:
          'The wiring, strengths and dynamics of one human brain, published so that a stranger can rerun the emulation and check it.',
      }),
    },
  ];

  const order = useMemo<readonly RefId[]>(() => {
    if (sel === null) return REF_IDS;
    const hit = REF_IDS.filter((id) => REFERENCES[id].problems.includes(sel));
    return [...hit, ...REF_IDS.filter((id) => !hit.includes(id))];
  }, [sel]);
  const hits = useMemo(
    () => new Set<RefId>(sel === null ? [] : REF_IDS.filter((id) => REFERENCES[id].problems.includes(sel))),
    [sel],
  );
  const dimmed = useMemo(() => new Set<RefId>(sel === null ? [] : REF_IDS.filter((id) => !hits.has(id))), [sel, hits]);
  const marks = useMemo(() => {
    const m: Partial<Record<RefId, string>> = {};
    if (sel !== null) for (const id of hits) m[id] = t('open.bears', { defaultValue: 'Bears on problem {{p}}', p: sel });
    return m;
  }, [sel, hits, t]);

  // The list reorders with a 240 ms FLIP; reduced motion and the Globe motion setting reorder at once.
  const remember = () => {
    const map = new Map<string, DOMRect>();
    bib.current?.querySelectorAll<HTMLElement>('[data-ref]').forEach((el) => map.set(el.dataset.ref!, el.getBoundingClientRect()));
    rects.current = map;
  };
  useLayoutEffect(() => {
    const root = bib.current;
    if (!root || rects.current.size === 0) return;
    const before = rects.current;
    rects.current = new Map();
    if (prefersReducedMotion() || motionStill()) return;
    root.querySelectorAll<HTMLElement>('[data-ref]').forEach((el) => {
      const was = before.get(el.dataset.ref!);
      if (!was) return;
      const dy = was.top - el.getBoundingClientRect().top;
      if (Math.abs(dy) < 1 || typeof el.animate !== 'function') return;
      el.animate([{ transform: `translateY(${dy}px)` }, { transform: 'none' }], { duration: 400, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' } /* the pen curve, shell.css --ai-pen-* */);
    });
  }, [order]);
  const choose = (n: number) => {
    remember();
    setSel((cur) => (cur === n ? null : n));
  };
  const clear = () => {
    remember();
    setSel(null);
  };

  return (
    <AiPage id="open" ground="paper" className="op">
      <header className="op-head">
        <PlateFigure
          className="op-plate"
          label={t('open.plate.label', { defaultValue: 'Fig. 1 · Cyanotype' })}
          src="/images/adaptive-intelligence/atkins-plate.webp"
          alt={t('open.plate.alt', {
            defaultValue:
              'A cyanotype of a branching seaweed, white on Prussian blue, its fronds dividing again and again like a nerve cell’s dendrites.',
          })}
          width={1000}
          height={1382}
          eager
          source={t('open.plate.src', {
            defaultValue: 'Anna Atkins, Cystoseira granulata, Photographs of British Algae, 1843–53. Public domain.',
          })}
        />
        <div className="op-head-text">
          <p className="op-kicker">{t('open.kicker', { defaultValue: 'Six problems, stated flatly' })}</p>
          <h1 className="op-title">{t('open.hero.title', { defaultValue: 'Open problems' })}</h1>
          <SpikeRule />
          <p className="op-first">
            {t('open.first', { defaultValue: 'Whole-brain emulation of a human has not been achieved.' })}
          </p>
          <p className="op-lede">
            {t('open.hero.line', {
              defaultValue:
                'What is not known, what has not been done, and what we would want settled before believing a bigger simulation.',
            })}
          </p>
        </div>
      </header>

      <section className="op-sheet" aria-labelledby="problems-h">
        <h2 className="op-h2" id="problems-h">
          {t('open.list.title', { defaultValue: 'Six things we do not know' })}
        </h2>
        <p className="op-hint">
          {t('open.hint', { defaultValue: 'Choose a numeral to see the works that bear on that problem.' })}
        </p>
        <ol className="op-list">
          {problems.map((p, i) => {
            const n = i + 1;
            const on = sel === n;
            return (
              <li key={p.id} className={`op-problem${on ? ' is-on' : ''}`}>
                <button
                  type="button"
                  className="op-num"
                  aria-pressed={on}
                  aria-label={t('open.pick', {
                    defaultValue: 'Problem {{n}}: {{title}}. Show the works that bear on it.',
                    n,
                    title: p.title,
                  })}
                  onClick={() => choose(n)}
                >
                  <span aria-hidden="true">{n}</span>
                  {on ? <span className="op-num-tag">{t('open.selected', { defaultValue: 'selected' })}</span> : null}
                </button>
                <div className="op-body">
                  <h3>{p.title}</h3>
                  <p>{p.body}</p>
                  <p className="op-solved">
                    <span>{t('open.solved.label', { defaultValue: 'What would count as solved' })}</span>
                    {p.solved}
                  </p>
                </div>
              </li>
            );
          })}
        </ol>
      </section>

      <section className="op-bib" aria-labelledby="bib-h">
        <h2 className="op-h2" id="bib-h">
          {t('open.bib.title', { defaultValue: 'Annotated bibliography' })}
        </h2>
        <p className="op-bib-lede">
          {t('open.bib.lede', {
            defaultValue:
              'Every paper the site cites, with what it is cited for. Adaptive Intelligence is fictional; the literature is real, and the authors are not affiliated with us.',
          })}
        </p>
        <p className="op-status" role="status">
          {sel === null ? (
            ''
          ) : (
            <>
              {t('open.filter.status', {
                defaultValue: 'Problem {{p}} selected: the {{n}} works that bear on it come first.',
                p: sel,
                n: hits.size,
              })}{' '}
              <button type="button" className="op-clear" onClick={clear}>
                {t('open.filter.all', { defaultValue: 'Show every work in order' })}
              </button>
            </>
          )}
        </p>
        <div ref={bib}>
          <RefList ids={order} notes={notes} dimmed={dimmed} marks={marks} className="op-refs" />
        </div>
      </section>

      <footer className="op-foot">
        <p className="op-foot-line">
          {t('open.close.line', { defaultValue: 'Say what is unknown before saying what is possible.' })}
        </p>
        <p className="op-foot-links">
          <Link to="/adaptive-intelligence/ethics" className="op-link">
            {t('open.close.ethics', { defaultValue: 'The ethics questions' })}
          </Link>
          <Link to="/adaptive-intelligence/method" className="op-link">
            {t('open.close.method', { defaultValue: 'How we validate' })}
          </Link>
        </p>
      </footer>
    </AiPage>
  );
}
