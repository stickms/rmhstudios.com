/**
 * The annotated bibliography: a library's shelf list printed on the lapis, its title band a marbled endpaper with the
 * years drawn in it. Every work the
 * site cites, grouped by topic, each with an anchor (`#<id>`) that inline
 * citations link to. Bibliographic data is not translated; the topic notes and annotations are.
 */
import { useEffect, useMemo, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { citedOn, decades, filterWorks, yearCounts, yearSpan } from '../data/bibliography';
import type { YearRange } from '../data/bibliography';
import { useCapabilityList } from '../data/capabilities';
import { CITATIONS } from '../data/citations';
import type { Citation, CitationId, Topic } from '../data/citations';
import { useRegionList } from '../data/regions';
import { DlLink } from '../shared';
import { TitleBand } from '../pieces';
import type { DlTo } from '../shared';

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

const CITATION_LIST: readonly Citation[] = CITATIONS;
const SPAN = yearSpan(CITATION_LIST);
const DECADES = decades(SPAN);

export function BibliographyPage() {
  const { t } = useTranslation('c-deeplink');
  const topics = useTopicCopy();
  const notes = useAnnotations();
  const regions = useRegionList();
  const caps = useCapabilityList();
  const [topic, setTopic] = useState<Topic | null>(null);
  const [range, setRange] = useState<YearRange | null>(null);
  const [query, setQuery] = useState('');
  const [filterOpen, setFilterOpen] = useState(false);
  // On a phone the strip is a picture (the decade chips are the controls), so its bars are not 74 tiny buttons.
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia('(max-width: 899px)');
    const on = () => setNarrow(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);

  const shown = useMemo(() => filterWorks(CITATION_LIST, { topic, range, query }, (id) => notes[id as CitationId]), [topic, range, query, notes]);
  const total = useMemo(() => yearCounts(CITATION_LIST, SPAN), []);
  const ofTopic = useMemo(() => yearCounts(CITATION_LIST, SPAN, topic), [topic]);
  const peak = Math.max(...total.map((y) => y.n));
  const backlinks = useMemo(() => {
    const lists = [
      ...caps.map((c) => ({ id: c.id, label: c.name, to: `/deeplink/capabilities/${c.id}` as DlTo, cites: c.cites })),
      ...regions.map((r) => ({ id: r.id, label: r.name, to: `/deeplink/atlas/${r.id}` as DlTo, cites: r.cites })),
    ];
    return citedOn(lists);
  }, [caps, regions]);

  const pickYear = (y: number) =>
    setRange((r) => (!r ? [y, y] : r[0] === r[1] && r[0] !== y ? [Math.min(r[0], y), Math.max(r[0], y)] : r[0] === y && r[1] === y ? null : [y, y]));
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') setRange(null);
  };
  // The strip is one tab stop; the arrow keys move along the years (time runs left to right in every language).
  const [stop, setStop] = useState(SPAN[1]);
  const onStrip = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : e.key === 'Home' ? -999 : e.key === 'End' ? 999 : 0;
    if (!step) return;
    e.preventDefault();
    const next = Math.min(SPAN[1], Math.max(SPAN[0], stop + step));
    setStop(next);
    e.currentTarget.querySelectorAll<HTMLButtonElement>('.bb-year')[next - SPAN[0]]?.focus();
  };
  const inRange = (y: number) => (range ? y >= range[0] && y <= range[1] : false);
  const rangeLabel = range ? (range[0] === range[1] ? String(range[0]) : `${range[0]}–${range[1]}`) : null;

  return (
    <div className="bb" role="presentation" onKeyDown={onKey}>
      <div className="bb-marble">
        <TitleBand
          size="md"
          className="bb-title"
          eyebrow={t('bib.eyebrow', { defaultValue: 'References' })}
          title={<span className="bb-h1">{t('bib.title', { defaultValue: 'Annotated bibliography' })}</span>}
          lede={t('bib.lede', {
            defaultValue:
              'Every work this site cites is real and published. RMH Deeplink is not. Check any claim here against the original before relying on it; where we were not sure of a volume or page number we left it out.',
          })}
        />
        <div className="bb-strip" role="group" onKeyDown={onStrip} aria-label={t('bib.strip', { defaultValue: 'Works per year, {{from}} to {{to}}; arrow keys move along the years, time runs left to right', from: SPAN[0], to: SPAN[1] })}>
          <div className="bb-bars">
            {total.map((y, i) => {
              const sel = inRange(y.year);
              const own = ofTopic[i]!.n;
              if (narrow) {
                return (
                  <span key={y.year} className="bb-year" data-selected={sel ? 'true' : undefined} aria-hidden="true">
                    <span className="bb-bar bb-bar-all" style={{ blockSize: `${(y.n / peak) * 100}%` }} />
                    {topic ? <span className="bb-bar bb-bar-topic" style={{ blockSize: `${(own / peak) * 100}%` }} /> : null}
                  </span>
                );
              }
              return (
                <button
                  key={y.year}
                  type="button"
                  className="bb-year"
                  data-selected={sel ? 'true' : undefined}
                  aria-pressed={sel}
                  tabIndex={y.year === stop ? 0 : -1}
                  onFocus={() => setStop(y.year)}
                  aria-label={t('bib.year-label', { defaultValue: '{{year}}: {{n}} works', year: y.year, n: y.n })}
                  title={`${y.year}: ${y.n}`}
                  onClick={() => pickYear(y.year)}
                >
                  <span className="bb-bar bb-bar-all" style={{ blockSize: `${(y.n / peak) * 100}%` }} />
                  {topic ? <span className="bb-bar bb-bar-topic" style={{ blockSize: `${(own / peak) * 100}%` }} /> : null}
                </button>
              );
            })}
          </div>
          <div className="bb-axis" aria-hidden="true">
            {DECADES.filter((d) => d >= SPAN[0] || (DECADES[1] ?? d + 10) - SPAN[0] > 7).map((d) => (
              <span key={d} className="bb-tick" style={{ insetInlineStart: `${((Math.max(d, SPAN[0]) - SPAN[0]) / (SPAN[1] - SPAN[0] + 1)) * 100}%` }}>
                {d}
              </span>
            ))}
          </div>
        </div>
      </div>

      <section className="bb-instrument" aria-label={t('bib.filters', { defaultValue: 'Filter the references' })}>
        <button type="button" className="dl-btn bb-filter-toggle" aria-expanded={filterOpen} aria-controls="bb-controls" onClick={() => setFilterOpen((o) => !o)}>
          {t('bib.filter', { defaultValue: 'Filter' })}
        </button>
        <div className="bb-controls" id="bb-controls" data-open={filterOpen ? 'true' : undefined}>
          <div className="bb-decades" role="group" aria-label={t('bib.decades', { defaultValue: 'Decade' })}>
            {DECADES.map((d) => {
              const lo = Math.max(d, SPAN[0]);
              const hi = Math.min(d + 9, SPAN[1]);
              const on = range?.[0] === lo && range?.[1] === hi;
              return (
                <button key={d} type="button" className="bb-chip" aria-pressed={on} onClick={() => setRange(on ? null : [lo, hi])}>
                  {d}s
                </button>
              );
            })}
          </div>
          <div className="bb-topics" role="group" aria-label={t('bib.topics', { defaultValue: 'Topic' })}>
            <button type="button" className="bb-chip" aria-pressed={topic === null} onClick={() => setTopic(null)}>
              {t('bib.all', { defaultValue: 'All' })}
            </button>
            {TOPICS.map((tp) => (
              <button key={tp} type="button" className="bb-chip" aria-pressed={topic === tp} onClick={() => setTopic(topic === tp ? null : tp)}>
                {topics[tp].title}
              </button>
            ))}
          </div>
          <label className="bb-search">
            <span className="bb-search-label dl-sc">{t('bib.search', { defaultValue: 'Search authors, titles, venues' })}</span>
            <input type="search" value={query} onChange={(e) => setQuery(e.target.value)} autoComplete="off" spellCheck={false} />
          </label>
        </div>

        <p className="bb-readout" role="status">
          <span className="bb-readout-n">{t('bib.readout', { defaultValue: '{{n}} of {{total}} works', n: shown.length, total: CITATION_LIST.length })}</span>
          {rangeLabel ? <span>{t('bib.readout-years', { defaultValue: ', {{years}}', years: rangeLabel })}</span> : null}
          {topic ? <span>{t('bib.readout-topic', { defaultValue: ', {{topic}}', topic: topics[topic].title })}</span> : null}
          {range || topic || query ? (
            <button
              type="button"
              className="bb-clear"
              onClick={() => {
                setRange(null);
                setTopic(null);
                setQuery('');
              }}
            >
              {t('bib.clear', { defaultValue: 'Clear (Esc clears the years)' })}
            </button>
          ) : null}
        </p>
      </section>

      {TOPICS.map((tp, ti) => {
        const entries = shown.filter((c) => c.topic === tp);
        if (entries.length === 0) return null;
        return (
          <section key={tp} className="bb-topic" aria-labelledby={`bb-topic-${tp}`}>
            {ti > 0 && ti % 2 === 0 ? <div className="dl-rule" data-dl-ornament="rule" aria-hidden="true" /> : null}
            <header className="bb-topic-head">
              <h2 id={`bb-topic-${tp}`} className="bb-topic-title dl-sc">
                {topics[tp].title}
              </h2>
              <p className="bb-topic-note">{topics[tp].note}</p>
            </header>
            <ol className="bb-list">
              {entries.map((c) => {
                const on = backlinks.get(c.id) ?? [];
                const annotation = notes[c.id as CitationId];
                return (
                  <li key={c.id} id={c.id} className="bb-row">
                    <p className="bb-ref" data-topic={tp}>
                      <span className="bb-tag dl-sc">{topics[tp].title}</span>
                      <span className="bb-authors">{c.authors}</span> · <span className="bb-year-n">{c.year}</span> · <cite className="bb-work">{c.title}</cite>.{' '}
                      <span className="bb-venue">{c.venue}</span>
                      {'where' in c && c.where ? <span className="bb-where"> {c.where}</span> : null}.
                    </p>
                    {annotation || on.length ? (
                      <div className="bb-note">
                        {annotation ? <p>{annotation}</p> : null}
                        {on.length ? (
                          <p className="bb-cited">
                            <span className="bb-cited-label">{t('bib.cited-on', { defaultValue: 'Cited on' })}</span>{' '}
                            {on.map((l, i) => (
                              <span key={l.to}>
                                {i ? ', ' : ''}
                                <DlLink to={l.to}>{l.label}</DlLink>
                              </span>
                            ))}
                          </p>
                        ) : null}
                      </div>
                    ) : null}
                  </li>
                );
              })}
            </ol>
          </section>
        );
      })}
      {shown.length === 0 ? (
        <p className="bb-empty" role="status">
          {t('bib.empty', { defaultValue: 'No work matches. Widen the years or clear the search.' })}
        </p>
      ) : null}
    </div>
  );
}
