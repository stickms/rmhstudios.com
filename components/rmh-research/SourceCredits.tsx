/**
 * The sources named beside their data. `RequiredCredits` is the two notices the terms ask for wherever the data shows:
 * NCBI's line with its disclaimer and copyright links for PubMed, and arXiv's own sentence (exact in English, no logo,
 * no colours). `SourceCredits` is the paper page's block in the rail: which index gave the record, the abstract and
 * the citation count, then the notices those sources require. The open (CC0) sources need nothing more than their
 * name, and get nothing more.
 */
import { Fragment, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import {
  NCBI_COPYRIGHT_URL,
  NCBI_DISCLAIMER_URL,
  requiredCredits,
  SOURCES,
  type SourceId,
} from '@/lib/rmh-research/scholar/sources';
import type { Provenance } from '@/lib/rmh-research/scholar/types';
import { useListFormat } from './shared';

/** A marker that survives translation and interpolation, so a name inside a sentence can become a link. */
const mark = (i: number) => `${i}`;

/** Split a translated sentence on its markers and put the nodes in their places. */
export function linkify(text: string, nodes: readonly ReactNode[]): ReactNode[] {
  return text.split(/(\d+)/).map((part, i) => (i % 2 === 1 ? <Fragment key={i}>{nodes[Number(part)]}</Fragment> : part));
}

/** A source's name linked to its home, shown as the proper noun it is in every language. */
export function SourceName({ id }: { id: SourceId }) {
  const s = SOURCES[id];
  return (
    <a href={s.home} target="_blank" rel="noopener">
      {s.name}
    </a>
  );
}

/** NCBI's notice and arXiv's sentence, each only when its source was used. */
export function RequiredCredits({ ncbi, arxiv }: { ncbi: boolean; arxiv: boolean }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <>
      {ncbi ? (
        <p className="rr-credit-ncbi">
          {t('rr-credit-ncbi', { defaultValue: 'PubMed records come from the U.S. National Library of Medicine.' })}{' '}
          <a href={NCBI_DISCLAIMER_URL} target="_blank" rel="noopener">
            {t('rr-credit-ncbi-disclaimer', { defaultValue: 'NCBI disclaimer' })}
          </a>
          {' · '}
          <a href={NCBI_COPYRIGHT_URL} target="_blank" rel="noopener">
            {t('rr-credit-ncbi-copyright', { defaultValue: 'Copyright' })}
          </a>
        </p>
      ) : null}
      {arxiv ? <p className="rr-credit-arxiv">{t('rr-credit-arxiv', { defaultValue: 'Thank you to arXiv for use of its open access interoperability.' })}</p> : null}
    </>
  );
}

/** "Data from OpenAlex, Crossref and PubMed.", each name linked. */
export function DataFrom({ used }: { used: readonly SourceId[] }) {
  const { t } = useTranslation('c-rmh-research');
  const list = useListFormat();
  const ids = [...new Set(used)];
  if (!ids.length) return null;
  const text = t('rr-credit-data', { defaultValue: 'Data from {{list}}.', list: list(ids.map((_, i) => mark(i))) });
  return <p>{linkify(text, ids.map((id) => <SourceName key={id} id={id} />))}</p>;
}

/**
 * The paper page's sources. With `provenance`, one line each for the record, the abstract and the citation count;
 * without it (a record cached before provenance was kept), the sources used, listed. Then the required notices: NCBI's
 * when PubMed gave anything, arXiv's when the paper has an arXiv id or record.
 */
export function SourceCredits({ used, provenance, arxivId }: { used: readonly SourceId[]; provenance?: Provenance; arxivId?: string | null }) {
  const { t } = useTranslation('c-rmh-research');
  const fromProvenance: SourceId[] = provenance
    ? [provenance.record, ...(provenance.abstract ? [provenance.abstract] : []), ...(provenance.citedBy ? [provenance.citedBy] : [])]
    : [];
  const all = [...new Set<SourceId>([...used, ...fromProvenance, ...(arxivId ? (['arxiv'] as const) : [])])];
  const need = requiredCredits(all);
  // Sources used that no provenance line names (arXiv is named by its own sentence).
  const rest = all.filter((id) => !fromProvenance.includes(id) && id !== 'arxiv');
  const line = (key: 'record' | 'abstract' | 'cites', id: SourceId) => {
    const text =
      key === 'record'
        ? t('rr-wk-record-from', { defaultValue: 'Record from {{source}}.', source: mark(0) })
        : key === 'abstract'
          ? t('rr-wk-abstract-from', { defaultValue: 'Abstract from {{source}}.', source: mark(0) })
          : t('rr-wk-cites-from', { defaultValue: 'Citation count from {{source}}.', source: mark(0) });
    return <p key={key}>{linkify(text, [<SourceName key={id} id={id} />])}</p>;
  };
  return (
    <section className="rr-panel wk-sources" aria-labelledby="wk-sources">
      <h2 id="wk-sources" className="rr-label">
        {t('rr-foot-sources', { defaultValue: 'Sources' })}
      </h2>
      <div className="rr-credits">
        {provenance ? (
          <>
            {line('record', provenance.record)}
            {provenance.abstract ? line('abstract', provenance.abstract) : null}
            {provenance.citedBy ? line('cites', provenance.citedBy) : null}
            <DataFrom used={rest} />
          </>
        ) : (
          <DataFrom used={all} />
        )}
        <RequiredCredits ncbi={need.ncbi} arxiv={need.arxiv} />
      </div>
    </section>
  );
}
