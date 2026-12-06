/**
 * Open problems: an honest list of what is not known or not achieved, followed
 * by the annotated bibliography the site rests on. Whole-brain emulation of a
 * human has not been achieved, and this page says so first.
 */
import { useTranslation } from 'react-i18next';
import { MomentumField } from '@/components/venture-fx';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Neuron } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';
import { RefList } from '../Refs';
import { REF_IDS } from '../references';
import type { RefId } from '../references';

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
  const ref = usePageMotion<HTMLDivElement>();
  const notes = useReferenceNotes();
  const problems = [
    {
      id: 'wiring',
      title: t('open.wiring.title', { defaultValue: 'Wiring is not a model' }),
      body: t('open.wiring.body', {
        defaultValue:
          'A connectome says which neurons connect, not how strongly, with which sign, on which timescale or with what plasticity. Two animals with identical wiring can differ in all of these, and simulation cannot recover them from the graph alone.',
      }),
    },
    {
      id: 'param',
      title: t('open.param.title', { defaultValue: 'Parameters are underdetermined' }),
      body: t('open.param.body', {
        defaultValue:
          'Many different parameter sets give the same firing statistics. A fit to the data that exist does not identify the model, so predictions from it carry a spread that is rarely reported.',
      }),
    },
    {
      id: 'scale',
      title: t('open.scale.title', { defaultValue: 'The right level of detail is unknown' }),
      body: t('open.scale.body', {
        defaultValue:
          'Point neurons, compartments, ion channels, molecules: which differences change behaviour is itself the question. The roadmap literature lists the levels and does not settle which is enough.',
      }),
    },
    {
      id: 'valid',
      title: t('open.valid.title', { defaultValue: 'No agreed test of equivalence' }),
      body: t('open.valid.body', {
        defaultValue:
          'For a small network “matches” can be defined by statistics. For a whole nervous system there is no agreed behavioural or physiological standard against which an emulation could be called faithful.',
      }),
    },
    {
      id: 'cost',
      title: t('open.cost.title', { defaultValue: 'Compute and memory at the top of the ladder' }),
      body: t('open.cost.body', {
        defaultValue:
          'Even the point-neuron count for a human brain is a large supercomputing problem, and it prices a model that is certainly too simple. Detailed models cost orders of magnitude more per neuron.',
      }),
    },
    {
      id: 'wbe',
      title: t('open.wbe.title', { defaultValue: 'Whole-brain emulation of a human has not been achieved' }),
      body: t('open.wbe.body', {
        defaultValue:
          'No human wiring diagram exists, and nothing on this site approaches one. The largest complete wiring diagram of an adult brain that we cite is that of a fly, and a simulation of it still needs the strengths and dynamics it does not contain.',
      }),
    },
  ];
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="VIII"
        family="Incognita"
        title={t('open.hero.title', { defaultValue: 'Open problems' })}
        line={t('open.hero.line', {
          defaultValue:
            'What is not known, what has not been done, and what we would want settled before believing a bigger simulation.',
        })}
        specimen={<Neuron seed={21} depth={5} className="k-phero-svg" />}
      />
      <section className="k-sec" aria-labelledby="problems-h">
        <div className="k-wrap">
          <PlateHead
            id="problems-h"
            plate="I"
            family="Problemata"
            title={t('open.list.title', { defaultValue: 'Six things we do not know' })}
          />
          <ol className="k-numbered k-numbered--steps" data-stagger="">
            {problems.map((p) => (
              <li key={p.id}>
                <strong>{p.title}.</strong> {p.body}
              </li>
            ))}
          </ol>
        </div>
      </section>
      <section className="k-sec" aria-label={t('open.gears.label', { defaultValue: 'Gears to turn' })}>
        <div className="k-wrap">
          <MomentumField
            label={t('open.gears.label', { defaultValue: 'Gears to turn' })}
            className="k-fx-field"
            gravity={0}
            float={0.15}
            bodies={[
              { shape: 'cylinder', color: '#c9a24d', metalness: 1, roughness: 0.3, size: 0.2, label: t('open.gears.a', { defaultValue: 'Parameters' }) },
              { shape: 'torus', color: '#c8794a', metalness: 1, roughness: 0.35, size: 0.19, label: t('open.gears.b', { defaultValue: 'Connections' }) },
              { shape: 'octahedron', color: '#43b39a', metalness: 0.8, roughness: 0.3, size: 0.17, label: t('open.gears.c', { defaultValue: 'Timescales' }) },
              { shape: 'icosahedron', color: '#3df2ff', metalness: 0.4, roughness: 0.2, size: 0.15, label: t('open.gears.d', { defaultValue: 'Noise' }) },
            ]}
          >
            <p className="k-fx-field-cap">
              {t('open.gears.cap', { defaultValue: 'Four things that are still unmeasured. Give them a push.' })}
            </p>
          </MomentumField>
        </div>
      </section>
      <Divider />
      <section className="k-sec k-reading" aria-labelledby="bib-h">
        <div className="k-wrap">
          <PlateHead
            id="bib-h"
            plate="II"
            family="Bibliotheca"
            title={t('open.bib.title', { defaultValue: 'Annotated bibliography' })}
            lede={t('open.bib.lede', {
              defaultValue:
                'Every paper the site cites, with what it is cited for. Adaptive Intelligence is fictional; the literature is real, and the authors are not affiliated with us.',
            })}
          />
          <RefList ids={REF_IDS} notes={notes} />
        </div>
      </section>
      <ClosingBand line={t('open.close.line', { defaultValue: 'Say what is unknown before saying what is possible.' })}>
        <Cta to="/adaptive-intelligence/ethics">{t('open.close.ethics', { defaultValue: 'The ethics questions' })}</Cta>
        <Cta to="/adaptive-intelligence/method" variant="line">
          {t('open.close.method', { defaultValue: 'How we validate' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
