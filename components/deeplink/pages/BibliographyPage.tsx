/**
 * The annotated bibliography: every work the site cites, grouped by topic, each with an anchor (`#<id>`) that inline
 * citations link to. Bibliographic data is not translated; the topic notes and annotations are.
 */
import { useTranslation } from 'react-i18next';
import { CITATIONS } from '../data/citations';
import type { CitationId, Topic } from '../data/citations';
import { usePageMotion } from '../motion/usePageMotion';
import { NextPlates, PageHero, SectionHead } from '../shared';

const TOPICS: readonly Topic[] = ['foundations', 'acquisition', 'decoding', 'closed-loop', 'evaluation', 'regions', 'ethics'];

function useTopicCopy(): Record<Topic, { title: string; note: string }> {
  const { t } = useTranslation('c-deeplink');
  return {
    foundations: {
      title: t('bib.topic.foundations', { defaultValue: 'Foundations' }),
      note: t('bib.topic.foundations-note', { defaultValue: 'Information theory, estimation, population coding and the first surveys of the field.' }),
    },
    acquisition: {
      title: t('bib.topic.acquisition', { defaultValue: 'Acquisition and spike sorting' }),
      note: t('bib.topic.acquisition-note', { defaultValue: 'Where extracellular signals come from, how they are recorded, and how spikes are found in them.' }),
    },
    decoding: {
      title: t('bib.topic.decoding', { defaultValue: 'Decoding' }),
      note: t('bib.topic.decoding-note', { defaultValue: 'From linear filters to latent dynamics, and the communication results built on them.' }),
    },
    'closed-loop': {
      title: t('bib.topic.closed-loop', { defaultValue: 'Closed loop and calibration' }),
      note: t('bib.topic.closed-loop-note', { defaultValue: 'What changes when the user sees the output, and how decoders are kept calibrated over time.' }),
    },
    evaluation: {
      title: t('bib.topic.evaluation', { defaultValue: 'Evaluation and reporting' }),
      note: t('bib.topic.evaluation-note', { defaultValue: 'Chance levels, circularity, error bars, rate metrics and documentation.' }),
    },
    regions: {
      title: t('bib.topic.regions', { defaultValue: 'Regions of the atlas' }),
      note: t('bib.topic.regions-note', { defaultValue: 'Studies the atlas plates draw on for what can be read out where.' }),
    },
    ethics: {
      title: t('bib.topic.ethics', { defaultValue: 'Ethics and governance' }),
      note: t('bib.topic.ethics-note', { defaultValue: 'Neuro-rights, priorities for neurotechnology, policy and privacy.' }),
    },
  };
}

/** Annotations for the works the site leans on hardest. */
function useAnnotations(): Partial<Record<CitationId, string>> {
  const { t } = useTranslation('c-deeplink');
  return {
    shannon1948: t('bib.note.shannon1948', { defaultValue: 'Defines information in bits; the ITR formula is mutual information over a symmetric channel.' }),
    kalman1960: t('bib.note.kalman1960', { defaultValue: 'The recursive linear estimator behind most cursor decoders.' }),
    georgopoulos1986: t('bib.note.georgopoulos1986', { defaultValue: 'Population vector: movement direction read from many broadly tuned cells.' }),
    wolpaw2002: t('bib.note.wolpaw2002', { defaultValue: 'The standard review, and the source of the ITR formula most papers use.' }),
    buzsaki2012: t('bib.note.buzsaki2012', { defaultValue: 'What the extracellular signal is made of, from spikes to EEG.' }),
    quiroga2004: t('bib.note.quiroga2004', { defaultValue: 'The median-based noise estimate used for spike thresholds.' }),
    pachitariu2016: t('bib.note.pachitariu2016', { defaultValue: 'Template-matching sorting at the scale of high-density probes.' }),
    buccino2020: t('bib.note.buccino2020', { defaultValue: 'One interface to many sorters, which makes comparing them routine.' }),
    wu2006: t('bib.note.wu2006', { defaultValue: 'The Kalman decoder for motor cortex, with the model the worked example uses.' }),
    gilja2012: t('bib.note.gilja2012', { defaultValue: 'ReFIT: retraining on intention-corrected closed-loop data.' }),
    sussillo2012: t('bib.note.sussillo2012', { defaultValue: 'A recurrent network decoder in closed loop.' }),
    pandarinath2018: t('bib.note.pandarinath2018', { defaultValue: 'LFADS: single-trial latent dynamics inferred by a sequential auto-encoder.' }),
    willett2021: t('bib.note.willett2021', { defaultValue: 'Attempted handwriting decoded to text; a reference point for communication rates.' }),
    willett2023: t('bib.note.willett2023', { defaultValue: 'Attempted speech decoded from intracortical arrays, with error rates reported by vocabulary size.' }),
    metzger2023: t('bib.note.metzger2023', { defaultValue: 'Speech decoding from surface electrodes, to text, audio and an animated avatar.' }),
    cunningham2011: t('bib.note.cunningham2011', { defaultValue: 'A closed-loop simulator: why offline accuracy misleads.' }),
    orsborn2014: t('bib.note.orsborn2014', { defaultValue: 'Decoder adaptation and neural adaptation shaping each other.' }),
    jarosiewicz2015: t('bib.note.jarosiewicz2015', { defaultValue: 'Recalibration during use, without stopping for calibration blocks.' }),
    degenhart2020: t('bib.note.degenhart2020', { defaultValue: 'Stabilising a decoder by aligning low-dimensional neural spaces across days.' }),
    kriegeskorte2009: t('bib.note.kriegeskorte2009', { defaultValue: 'Double dipping and how it inflates effects.' }),
    combrisson2015: t('bib.note.combrisson2015', { defaultValue: 'Chance levels for finite test sets, with the binomial threshold the instrument computes.' }),
    varoquaux2018: t('bib.note.varoquaux2018', { defaultValue: 'Why cross-validated accuracy on small samples has wide error bars.' }),
    thompson2014: t('bib.note.thompson2014', { defaultValue: 'A tutorial on measuring BCI performance, and on what ITR leaves out.' }),
    gebru2021: t('bib.note.gebru2021', { defaultValue: 'Datasheets: what a dataset should say about itself.' }),
    mitchell2019: t('bib.note.mitchell2019', { defaultValue: 'Model cards: what a model should say about itself.' }),
    ienca2017: t('bib.note.ienca2017', { defaultValue: 'Proposes cognitive liberty, mental privacy, mental integrity and psychological continuity as rights.' }),
    yuste2017: t('bib.note.yuste2017', { defaultValue: 'Four priorities: privacy and consent, agency and identity, augmentation, and bias.' }),
    oecd2019: t('bib.note.oecd2019', { defaultValue: 'The first intergovernmental standard for neurotechnology.' }),
    dwork2014: t('bib.note.dwork2014', { defaultValue: 'Differential privacy, for releasing aggregates without exposing individuals.' }),
  };
}

export function BibliographyPage() {
  const { t } = useTranslation('c-deeplink');
  const topics = useTopicCopy();
  const notes = useAnnotations();
  const scope = usePageMotion<HTMLDivElement>();
  return (
    <div ref={scope} className="dl-page dl-bib">
      <PageHero
        plate={t('bib.plate', { defaultValue: 'Plate VIII' })}
        label={t('bib.label', { defaultValue: 'The library of the cabinet' })}
        title={t('bib.title', { defaultValue: 'Annotated bibliography' })}
        lede={t('bib.lede', {
          defaultValue:
            'Every work this site cites is real and published. RMH Deeplink is not. Check any claim here against the original before relying on it; where we were not sure of a volume or page number we left it out.',
        })}
      />
      {TOPICS.map((topic) => {
        const entries = CITATIONS.filter((c) => c.topic === topic);
        return (
          <section key={topic} className="dl-section dl-wrap" aria-labelledby={`dl-bib-${topic}`}>
            <SectionHead id={`dl-bib-${topic}`} label={topics[topic].note} title={topics[topic].title} />
            <ol className="dl-bib-list">
              {entries.map((c) => {
                const note = notes[c.id as CitationId];
                return (
                  <li key={c.id} id={c.id} className="dl-bib-entry dl-rise">
                    <p className="dl-bib-ref">
                      <span className="dl-ref-authors">{c.authors}</span> ({c.year}). <cite>{c.title}</cite>.{' '}
                      <span className="dl-ref-venue">{c.venue}</span>
                      {'where' in c && c.where ? ` ${c.where}` : ''}.
                    </p>
                    {note ? <p className="dl-bib-note">{note}</p> : null}
                  </li>
                );
              })}
            </ol>
          </section>
        );
      })}
      <NextPlates
        links={[
          {
            to: '/deeplink/open-problems',
            label: t('bib.next-open', { defaultValue: 'Open problems' }),
            line: t('bib.next-open-line', { defaultValue: 'Where the literature runs out.' }),
          },
          {
            to: '/deeplink/methods',
            label: t('bib.next-methods', { defaultValue: 'Methods' }),
            line: t('bib.next-methods-line', { defaultValue: 'How the works fit together.' }),
          },
        ]}
      />
    </div>
  );
}
