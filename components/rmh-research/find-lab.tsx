/**
 * The lab answer, above the papers: the head as a researcher row, how many of their papers are in the list, and the
 * people who publish with them most from the same place. The index holds no record of who is in a lab, so the list is
 * worded as what it is, co-authorship counted over a stated number of papers. The researchers a question names
 * (namesakes, the author filtered by) are the same rows.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { ResearcherSummary } from '@/lib/rmh-research/scholar/types';
import type { LabView } from './find-view';
import { formatFigure } from './notation';
import { ResearcherRow } from './rows';

const NS = 'c-rmh-research';
/** Co-authors shown before the rest fold away. */
const SHOWN = 8;

function Coauthor({ c }: { c: LabView['coauthors'][number] }) {
  const { t, i18n } = useTranslation(NS);
  const n = formatFigure(c.papers, i18n.language);
  return (
    <li className="sr-lab-co">
      <Link to="/rmh-research/authors/$authorId" params={{ authorId: c.id }} className="sr-lab-co-a">
        <bdi dir="auto" className="rr-src">
          {c.name}
        </bdi>
      </Link>
      <span className="sr-lab-co-n rr-num">
        {t('rr-find-co-papers', { defaultValue_one: '{{n}} paper', defaultValue: '{{n}} papers', count: c.papers, n })}
        {c.lastYear != null ? <>, {t('rr-find-co-last', { defaultValue: 'latest {{year}}', year: c.lastYear })}</> : null}
      </span>
    </li>
  );
}

export function FindLab({ lab }: { lab: LabView }) {
  const { t, i18n } = useTranslation(NS);
  const fig = (n: number) => formatFigure(n, i18n.language);
  const first = lab.coauthors.slice(0, SHOWN);
  const rest = lab.coauthors.slice(SHOWN);
  const heading =
    lab.counted === 'institution' && lab.institution
      ? t('rr-find-co-at', { defaultValue: 'Frequent co-authors at {{institution}}', institution: lab.institution })
      : t('rr-find-co-shared', { defaultValue: 'Frequent co-authors sharing an affiliation' });
  return (
    <section className="sr-lab" aria-labelledby="sr-lab-h">
      <h3 className="sr-legend" id="sr-lab-h">
        {t('rr-find-k-head', { defaultValue: 'Lab head' })}
      </h3>
      <ol className="rr-xrows sr-lab-head">
        <ResearcherRow person={lab.head} />
      </ol>
      {lab.papers != null ? (
        <p className="rr-meta sr-lab-n">
          {lab.institution
            ? t('rr-find-lab-papers-at', {
                defaultValue_one: '{{n}} paper at {{institution}}',
                defaultValue: '{{n}} papers at {{institution}}',
                count: lab.papers,
                n: fig(lab.papers),
                institution: lab.institution,
              })
            : t('rr-find-lab-papers', { defaultValue_one: '{{n}} paper', defaultValue: '{{n}} papers', count: lab.papers, n: fig(lab.papers) })}
        </p>
      ) : null}
      {lab.basis && lab.coauthors.length ? (
        <div className="sr-lab-cos">
          <h3 className="sr-legend">{heading}</h3>
          <p className="rr-meta sr-lab-basis">
            {lab.basis.sort === 'cited'
              ? t('rr-find-basis-cited', {
                  defaultValue: 'Counted from the {{n}} most cited of {{m}} papers.',
                  n: fig(lab.basis.papers),
                  m: fig(lab.basis.total),
                })
              : lab.basis.sort === 'newest'
                ? t('rr-find-basis-newest', {
                    defaultValue: 'Counted from the {{n}} newest of {{m}} papers.',
                    n: fig(lab.basis.papers),
                    m: fig(lab.basis.total),
                  })
                : t('rr-find-basis', { defaultValue: 'Counted from {{n}} of {{m}} papers.', n: fig(lab.basis.papers), m: fig(lab.basis.total) })}
          </p>
          <ul className="sr-lab-list">
            {first.map((c) => (
              <Coauthor key={c.id} c={c} />
            ))}
          </ul>
          {rest.length ? (
            <details className="sr-lab-more">
              <summary className="rr-xword">{t('rr-find-co-more', { defaultValue: '{{n}} more', n: fig(rest.length) })}</summary>
              <ul className="sr-lab-list">
                {rest.map((c) => (
                  <Coauthor key={c.id} c={c} />
                ))}
              </ul>
            </details>
          ) : null}
        </div>
      ) : null}
    </section>
  );
}

/** The researchers the question names, as the page shows researchers. */
export function FindPeople({ people }: { people: readonly ResearcherSummary[] }) {
  const { t } = useTranslation(NS);
  if (!people.length) return null;
  return (
    <section className="sr-people" aria-labelledby="sr-people-h">
      <h3 className="sr-legend" id="sr-people-h">
        {t('rr-sr-people', { defaultValue: 'Researchers' })}
      </h3>
      <ol className="rr-xrows">
        {people.map((p, i) => (
          <ResearcherRow key={p.id} person={p} i={i} />
        ))}
      </ol>
    </section>
  );
}
