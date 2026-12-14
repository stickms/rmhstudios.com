/**
 * /rmh-research/sources: the open indexes behind the site. The OpenAlex allowance today and what it holds back, then
 * every source with what it gives, its licence, its terms and whether it is answering, then the two notices the terms
 * ask for. Drawn on the fields page's recipe (the domain list of rows, `pages/fields.css`).
 */
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { sourcesQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { SOURCE_IDS, SOURCES, type BudgetLevel, type SourceId, type SourceInfo } from '@/lib/rmh-research/scholar/sources';
import type { SourceStatus } from '@/lib/rmh-research/scholar/types';
import { Trail } from './chrome';
import { RequiredCredits } from './SourceCredits';
import { useLocalTime } from './shared';

function useGives(): Record<SourceId, string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    openalex: t('rr-gives-openalex', { defaultValue: 'Papers, researchers, fields, citation counts and open copies.' }),
    crossref: t('rr-gives-crossref-notices', {
      defaultValue: 'DOI records for papers, books and datasets, with the retraction and correction notices Retraction Watch records.',
    }),
    pubmed: t('rr-gives-pubmed', { defaultValue: 'Biomedical papers and abstracts.' }),
    europepmc: t('rr-gives-europepmc', { defaultValue: 'Life-science papers and preprints.' }),
    arxiv: t('rr-gives-arxiv', { defaultValue: 'Preprints in physics, mathematics, computing and more.' }),
    datacite: t('rr-gives-datacite', { defaultValue: 'Datasets and software.' }),
    opencitations: t('rr-gives-opencitations', { defaultValue: 'Citation counts for papers OpenAlex lacks.' }),
    ror: t('rr-gives-ror', { defaultValue: 'Institution records.' }),
    wikidata: t('rr-gives-wikidata', { defaultValue: 'Facts about researchers.' }),
  };
}

function useLicences(): Record<SourceInfo['licence'], string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    cc0: t('rr-lic-cc0', { defaultValue: 'CC0' }),
    nlm: t('rr-lic-nlm', { defaultValue: 'NLM terms' }),
    ebi: t('rr-lic-ebi', { defaultValue: 'EMBL-EBI terms' }),
    facts: t('rr-lic-facts', { defaultValue: 'Open metadata' }),
  };
}

function useLevels(): Record<BudgetLevel, string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    normal: t('rr-level-normal', { defaultValue: 'Plenty left. Everything runs.' }),
    frugal: t('rr-level-frugal', { defaultValue: 'Under half left. OpenAlex search rests until tomorrow.' }),
    reserve: t('rr-level-reserve', { defaultValue: 'Under a quarter left. Citing papers load on request and r-index runs wait.' }),
    resting: t('rr-level-resting', { defaultValue: 'Used up for today. Lists show their last copy or the ten most cited.' }),
  };
}

/** Today's state of one source in words: answering, or resting until a time. A dash before the state is known. */
function Today({ status }: { status: SourceStatus | undefined }) {
  const { t } = useTranslation('c-rmh-research');
  const local = useLocalTime();
  if (!status) return <>–</>;
  if (status.state === 'resting') {
    return (
      <span className="so-state" data-state="resting" suppressHydrationWarning>
        {t('rr-sources-resting', { defaultValue: 'Resting until {{time}}', time: local(status.until) })}
      </span>
    );
  }
  return (
    <span className="so-state" data-state="ok">
      {t('rr-sources-ok', { defaultValue: 'Answering' })}
    </span>
  );
}

export default function SourcesPage() {
  const { t } = useTranslation('c-rmh-research');
  const local = useLocalTime();
  const gives = useGives();
  const licences = useLicences();
  const levels = useLevels();
  const state = useQuery(sourcesQueryOptions());
  const byId = new Map((state.data?.sources ?? []).map((s) => [s.id, s]));
  const level = state.data?.level;
  return (
    <div className="rr-wrap so">
      <header className="rr-pagehead">
        <Trail steps={[{ label: t('rr-foot-sources', { defaultValue: 'Sources' }) }]} />
        <h1 className="rr-h1">{t('rr-sources-title', { defaultValue: 'Where the data comes from' })}</h1>
        <p className="rr-lede">
          {t('rr-sources-lede', {
            defaultValue: 'Every paper, researcher and count on these pages comes from open indexes. Each one is named beside its data.',
          })}
        </p>
      </header>

      <section className="rr-panel so-level" aria-labelledby="so-level">
        <h2 id="so-level" className="rr-label">
          {t('rr-sources-level', { defaultValue: 'Today’s OpenAlex allowance' })}
        </h2>
        <p className="so-level-text" data-level={level}>
          {level ? levels[level] : '…'}
        </p>
        {level === 'resting' && state.data?.levelUntil ? (
          <p className="rr-meta" suppressHydrationWarning>
            {t('rr-sources-resting', { defaultValue: 'Resting until {{time}}', time: local(state.data.levelUntil) })}
          </p>
        ) : null}
      </section>

      <section className="rr-section" aria-labelledby="so-all">
        <h2 id="so-all" className="rr-h2 fl-all-title">
          {t('rr-foot-sources', { defaultValue: 'Sources' })}
        </h2>
        <ul className="so-list">
          {SOURCE_IDS.map((id) => {
            const s = SOURCES[id];
            return (
              <li key={id} className="so-row">
                <h3 className="so-name">
                  <a href={s.home} target="_blank" rel="noopener">
                    {s.name}
                  </a>
                </h3>
                <dl className="rr-kv so-kv">
                  <dt>{t('rr-sources-gives', { defaultValue: 'Gives' })}</dt>
                  <dd>{gives[id]}</dd>
                  <dt>{t('rr-sources-licence', { defaultValue: 'Licence' })}</dt>
                  <dd>{licences[s.licence]}</dd>
                  <dt>{t('rr-sources-terms', { defaultValue: 'Terms' })}</dt>
                  <dd>
                    <a className="rr-link" href={s.terms} target="_blank" rel="noopener">
                      {new URL(s.terms).host}
                    </a>
                  </dd>
                  <dt>{t('rr-sources-today', { defaultValue: 'Today' })}</dt>
                  <dd>
                    <Today status={state.data ? (byId.get(id) ?? { id, state: 'ok', until: null, lastOkAt: null }) : undefined} />
                  </dd>
                </dl>
              </li>
            );
          })}
        </ul>
        <div className="rr-credits so-credits">
          <RequiredCredits ncbi arxiv />
        </div>
      </section>
    </div>
  );
}
