/**
 * The researchers an answer holds, as rows of people: a lab's head, and the people who publish with them most from the
 * same place; or the researchers a question names. The index holds no record of who is in a lab, so the co-authors
 * are worded as what they are: co-authorship counted over a stated number of papers.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ResearcherSummary } from '@/lib/rmh-research/scholar/types';
import { useFig } from './fig';
import type { LabView } from './find-view';
import { Act } from './paper/controls';
import { PersonRow, Rows } from './paper/lists';

const NS = 'c-rmh-research';
/** Co-authors shown before the rest fold away. */
const SHOWN = 8;

/** A researcher's typed line: "r 42 · h 60 · 214 works". */
export function usePersonLine() {
  const { t } = useTranslation(NS);
  const fig = useFig();
  return (p: ResearcherSummary): string =>
    [
      p.r != null ? t('pp-sr-r', { defaultValue: 'r {{n}}', n: fig(p.r) }) : null,
      p.h != null ? t('pp-sr-h', { defaultValue: 'h {{n}}', n: fig(p.h) }) : null,
      t('pp-sr-works', { defaultValue_one: '{{n}} work', defaultValue: '{{n}} works', count: p.works, n: fig(p.works) }),
    ]
      .filter(Boolean)
      .join(' · ');
}

function Person({ p, n }: { p: ResearcherSummary; n?: string }) {
  const line = usePersonLine();
  return (
    <PersonRow
      n={n}
      name={p.name}
      link={{ to: '/rmh-research/authors/$authorId', params: { authorId: p.id } }}
      institution={p.institution?.name ?? null}
      line={line(p)}
    />
  );
}

/** How the co-authors were counted, in a sentence. Null when no paper could be counted. */
export function useBasisLine() {
  const { t } = useTranslation(NS);
  const fig = useFig();
  return (lab: LabView): string | null => {
    if (!lab.basis || !lab.coauthors.length) return null;
    const n = fig(lab.basis.papers);
    const m = fig(lab.basis.total);
    if (lab.basis.sort === 'cited') return t('rr-find-basis-cited', { defaultValue: 'Counted from the {{n}} most cited of {{m}} papers.', n, m });
    if (lab.basis.sort === 'newest') return t('rr-find-basis-newest', { defaultValue: 'Counted from the {{n}} newest of {{m}} papers.', n, m });
    return t('rr-find-basis', { defaultValue: 'Counted from {{n}} of {{m}} papers.', n, m });
  };
}

/** The lab: its head, then the frequent co-authors, each with the papers they share. */
export function LabRows({ lab, people }: { lab: LabView; people: readonly ResearcherSummary[] }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const basis = useBasisLine();
  const [all, setAll] = useState(false);
  const shown = all ? lab.coauthors : lab.coauthors.slice(0, SHOWN);
  const note = basis(lab);
  const heading =
    lab.counted === 'institution' && lab.institution
      ? t('rr-find-co-at', { defaultValue: 'Frequent co-authors at {{institution}}', institution: lab.institution })
      : t('rr-find-co-shared', { defaultValue: 'Frequent co-authors sharing an affiliation' });
  return (
    <>
      <Rows>
        <Person p={lab.head} />
        {people.map((p) => (
          <Person key={p.id} p={p} />
        ))}
      </Rows>
      {lab.coauthors.length ? (
        <>
          <h3 className="pp-sr-sub">{heading}</h3>
          {note ? <p className="pp-sr-note">{note}</p> : null}
          <Rows>
            {shown.map((c) => (
              <PersonRow
                key={c.id}
                name={c.name}
                link={{ to: '/rmh-research/authors/$authorId', params: { authorId: c.id } }}
                line={[
                  lab.basis
                    ? t('pp-sr-coauthor', {
                        defaultValue: 'frequent co-author, from {{n}} of {{m}} papers',
                        n: fig(c.papers),
                        m: fig(lab.basis.papers),
                      })
                    : t('pp-sr-coauthor-bare', { defaultValue: 'frequent co-author' }),
                  c.lastYear != null ? t('rr-find-co-last', { defaultValue: 'latest {{year}}', year: c.lastYear }) : null,
                ]
                  .filter(Boolean)
                  .join(' · ')}
              />
            ))}
          </Rows>
          {!all && lab.coauthors.length > SHOWN ? (
            <div>
              <Act onClick={() => setAll(true)}>{t('rr-find-co-more', { defaultValue: '{{n}} more', n: fig(lab.coauthors.length - SHOWN) })}</Act>
            </div>
          ) : null}
        </>
      ) : null}
    </>
  );
}

/** The researchers the question names. */
export function PeopleRows({ people }: { people: readonly ResearcherSummary[] }) {
  return (
    <Rows>
      {people.map((p) => (
        <Person key={p.id} p={p} />
      ))}
    </Rows>
  );
}

/** A list of researchers as the answer to a search for people, numbered from the page's start. */
export function ResearcherList({ people, start }: { people: readonly ResearcherSummary[]; start: number }) {
  const fig = useFig();
  return (
    <Rows ordered numbered>
      {people.map((p, i) => (
        <Person key={p.id} p={p} n={fig(start + i)} />
      ))}
    </Rows>
  );
}
