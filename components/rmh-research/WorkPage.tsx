/**
 * /rmh-research/paper/$paperId and /rmh-research/paper/doi/$: one paper, as the indexes hold it. The title and byline,
 * what can be opened (the free copy in the site's reader, the publisher's page), the abstract, its topics, who cites
 * it and what it cites (loaded when that part of the page is reached), its other versions, its citation in five
 * styles, the reader's shelf, its identifiers and the sources each part came from. OpenAlex first; Crossref, DataCite,
 * arXiv and PubMed hold the papers OpenAlex does not.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { Link, useParams } from '@tanstack/react-router';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { toCiteRecord } from '@/lib/rmh-research/cite-record';
import { isSavedWorkId } from '@/lib/rmh-research/library/model';
import { citationsQueryOptions, sourcesQueryOptions, workQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { arxivAbsUrl, SOURCES } from '@/lib/rmh-research/scholar/sources';
import type { Work, WorkVersion } from '@/lib/rmh-research/scholar/types';
import { HttpError } from '@/lib/http';
import { CitePanel } from './CitePanel';
import { Trail } from './chrome';
import { AlertIcon, ArrowIcon, CheckIcon, CopyIcon, ExternalIcon, PdfIcon } from './icons';
import { doiAddressFromSplat } from './paper-link';
import { Byline, FieldChip, LedgerSkeleton, OaMark, Pager, PaperA, SourceError, WorkRow, YearRuler } from './rows';
import { useArrival } from './arrive';
import { SaveButton, SaveControl } from './SaveControl';
import { SourceCredits } from './SourceCredits';
import { nextUtcMidnight, useLocalTime, useNumber } from './shared';

/** The paper's address from whichever route rendered the page: `$paperId`, or the DOI splat route's segments. */
function usePaperAddress(): string {
  const params: { paperId?: string; _splat?: string } = useParams({ strict: false });
  return params.paperId ?? doiAddressFromSplat(params._splat);
}

function CopyId({ value }: { value: string }) {
  const { t } = useTranslation('c-rmh-research');
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      className="rr-icon-btn"
      data-tip={done ? t('rr-copied', { defaultValue: 'Copied' }) : t('rr-copy', { defaultValue: 'Copy' })}
      aria-label={t('rr-copy-id', { defaultValue: 'Copy {{id}}', id: value })}
      onClick={() => {
        void navigator.clipboard?.writeText(value).then(() => {
          setDone(true);
          setTimeout(() => setDone(false), 1600);
        });
      }}
    >
      {done ? <CheckIcon /> : <CopyIcon />}
    </button>
  );
}

function Identifiers({ work }: { work: Work }) {
  const { t } = useTranslation('c-rmh-research');
  const rows: { k: string; v: string; href: string }[] = [];
  if (work.ids.doi) rows.push({ k: 'DOI', v: work.ids.doi, href: `https://doi.org/${work.ids.doi}` });
  if (work.ids.pmid) rows.push({ k: 'PMID', v: work.ids.pmid, href: `https://pubmed.ncbi.nlm.nih.gov/${work.ids.pmid}/` });
  if (work.ids.pmcid) rows.push({ k: 'PMCID', v: work.ids.pmcid, href: `https://www.ncbi.nlm.nih.gov/pmc/articles/${work.ids.pmcid}/` });
  if (work.ids.arxiv) rows.push({ k: 'arXiv', v: work.ids.arxiv, href: `https://arxiv.org/abs/${work.ids.arxiv}` });
  if (work.ids.openalex) rows.push({ k: 'OpenAlex', v: work.ids.openalex, href: `https://openalex.org/${work.ids.openalex}` });
  return (
    <section className="rr-panel wk-ids" aria-labelledby="wk-ids">
      <h2 id="wk-ids" className="rr-label">
        {t('rr-wk-ids', { defaultValue: 'Identifiers' })}
      </h2>
      <dl className="wk-id-list">
        {rows.map((r) => (
          <div key={r.k} className="wk-id-row">
            <dt className="rr-label">{r.k}</dt>
            <dd>
              <a className="rr-link rr-id" href={r.href} target="_blank" rel="noopener">
                {r.v}
              </a>
            </dd>
            <CopyId value={r.v} />
          </div>
        ))}
      </dl>
    </section>
  );
}

/** True once the element has come within 200px of the viewport (at once where IntersectionObserver is missing). */
function useNearView<T extends Element>() {
  const ref = useRef<T>(null);
  const [near, setNear] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (near || !el) return;
    if (typeof IntersectionObserver === 'undefined') {
      setNear(true);
      return;
    }
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setNear(true);
          io.disconnect();
        }
      },
      { rootMargin: '200px' },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [near]);
  return { ref, near };
}

/**
 * Who cites the paper and what it cites. The list costs OpenAlex credit, so it loads when this part of the page is
 * reached, and while the day's allowance is low (reserve or resting) only when the reader asks for it.
 */
function Citations({ work }: { work: Work }) {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  const local = useLocalTime();
  const [dir, setDir] = useState<'cited-by' | 'references'>(work.citedBy > 0 ? 'cited-by' : 'references');
  const [page, setPage] = useState(1);
  const [asked, setAsked] = useState(false);
  const { ref, near } = useNearView<HTMLElement>();
  const sources = useQuery(sourcesQueryOptions());
  const level = sources.data?.level;
  const held = level === 'reserve' || level === 'resting';
  const fromOpenAlex = work.source === 'openalex' && /^W\d+$/i.test(work.id);
  const list = useQuery({
    ...citationsQueryOptions(work.id, dir, page),
    placeholderData: keepPreviousData,
    enabled: fromOpenAlex && (asked || (near && !sources.isPending && !held)),
  });
  const arrive = useArrival(!list.isPending);
  // Records from the other indexes have no citation lists here: the tabs are not shown for them.
  if (!fromOpenAlex) return null;
  const pages = list.data ? Math.min(50, Math.ceil(list.data.total / list.data.perPage)) : 0;
  const max = Math.max(1, ...(list.data?.results ?? []).map((w) => w.citedBy));
  // A tab press counts as asking: the reader chose a list.
  const waiting = held && !asked && !list.data;
  return (
    <section ref={ref} className="wk-cites" aria-labelledby="wk-cites">
      <header className="rr-listhead">
        <h2 id="wk-cites" className="rr-h2">
          {t('rr-wk-graph', { defaultValue: 'In the literature' })}
        </h2>
        <div className="rr-tabs" role="group" aria-label={t('rr-wk-graph', { defaultValue: 'In the literature' })}>
          <button
            type="button"
            className="rr-tab"
            aria-pressed={dir === 'cited-by'}
            onClick={() => {
              setDir('cited-by');
              setPage(1);
              setAsked(true);
            }}
          >
            {t('rr-wk-cited-by', { defaultValue: 'Cited by' })} <span className="rr-num">{num(work.citedBy)}</span>
          </button>
          <button
            type="button"
            className="rr-tab"
            aria-pressed={dir === 'references'}
            onClick={() => {
              setDir('references');
              setPage(1);
              setAsked(true);
            }}
          >
            {t('rr-wk-references', { defaultValue: 'References' })} <span className="rr-num">{num(work.referenceCount)}</span>
          </button>
        </div>
      </header>
      {waiting ? (
        <div className="wk-held">
          <button type="button" className="rr-btn" onClick={() => setAsked(true)}>
            {t('rr-wk-show-cites', { defaultValue: 'Show citing papers' })}
          </button>
        </div>
      ) : list.isPending ? (
        <LedgerSkeleton rows={4} />
      ) : list.isError ? (
        <SourceError onRetry={() => void list.refetch()} />
      ) : list.data.results.length === 0 ? (
        <p className="rr-mute wk-none">
          {dir === 'cited-by'
            ? t('rr-wk-no-cites', { defaultValue: 'No citing papers in the index yet.' })
            : t('rr-wk-no-refs', { defaultValue: 'The index lists no references for this paper.' })}
        </p>
      ) : (
        <>
          {list.data.mode === 'top' ? (
            <p className="rr-meta wk-top" suppressHydrationWarning>
              {dir === 'cited-by'
                ? t('rr-wk-cites-top', {
                    defaultValue: 'The ten most cited citing papers. The full list returns after {{time}}.',
                    time: local(list.data.until ?? nextUtcMidnight()),
                  })
                : t('rr-rs-works-top', {
                    defaultValue: 'The ten most cited papers. The full list returns after {{time}}.',
                    time: local(list.data.until ?? nextUtcMidnight()),
                  })}
            </p>
          ) : null}
          <ol className={`rr-ledger ${arrive}`} aria-busy={list.isFetching}>
            {list.data.results.map((w, i) => (
              <WorkRow key={w.id || `${w.title}-${i}`} work={w} n={(page - 1) * list.data.perPage + i + 1} max={max} i={i} />
            ))}
          </ol>
          {list.data.mode === 'top' ? null : (
            <Pager
              page={page}
              pages={pages}
              prev={
                page > 1 ? (
                  <button type="button" className="rr-btn" onClick={() => setPage(page - 1)}>
                    {t('rr-prev', { defaultValue: 'Previous' })}
                  </button>
                ) : (
                  <span />
                )
              }
              next={
                page < pages ? (
                  <button type="button" className="rr-btn" onClick={() => setPage(page + 1)}>
                    {t('rr-next', { defaultValue: 'Next' })}
                    <ArrowIcon />
                  </button>
                ) : (
                  <span />
                )
              }
            />
          )}
        </>
      )}
    </section>
  );
}

/** The paper's other versions: its preprint, its published article, a copy elsewhere. Each links to its own page. */
function Versions({ versions }: { versions: readonly WorkVersion[] }) {
  const { t } = useTranslation('c-rmh-research');
  if (!versions.length) return null;
  const kindLabel = (v: WorkVersion) =>
    v.kind === 'preprint'
      ? t('rr-wk-version-preprint', { defaultValue: 'Preprint' })
      : v.kind === 'published'
        ? t('rr-wk-version-published', { defaultValue: 'Published' })
        : SOURCES[v.source].name;
  return (
    <section className="rr-panel wk-versions" aria-labelledby="wk-versions">
      <h2 id="wk-versions" className="rr-label">
        {t('rr-wk-versions', { defaultValue: 'Versions' })}
      </h2>
      <ul className="wk-version-list">
        {versions.map((v, i) => (
          <li key={`${v.id || v.url || v.doi || ''}-${i}`} className="wk-version">
            <span className="rr-label">{kindLabel(v)}</span>
            <PaperA id={v.id} landing={v.url ?? (v.doi ? `https://doi.org/${v.doi}` : null)} className="rr-link wk-version-link rr-src">
              {[v.venue ?? SOURCES[v.source].name, v.year].filter(Boolean).join(', ')}
            </PaperA>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Abstract({ text }: { text: string | null }) {
  const { t } = useTranslation('c-rmh-research');
  if (!text) {
    return <p className="rr-mute">{t('rr-wk-no-abstract', { defaultValue: 'The sources hold no abstract for this paper.' })}</p>;
  }
  // PubMed's structured abstracts come with their section labels on their own lines.
  return (
    <div className="rr-prose wk-abstract rr-src">
      {text.split(/\n+/).map((p, i) => (
        <p key={i}>{p}</p>
      ))}
    </div>
  );
}

function WorkBody({ work }: { work: Work }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const num = useNumber();
  const pdf = work.locations.pdfUrl;
  // The reader opens only a free copy whose licence lets the site keep and serve it; any other free copy is linked to
  // at its host below.
  const readable = work.locations.readable;
  const rec = useMemo(() => toCiteRecord(work), [work]);
  const fromArxiv = work.source === 'arxiv';
  const landing = fromArxiv && work.ids.arxiv
    ? arxivAbsUrl(work.ids.arxiv)
    : (work.locations.landingUrl ?? (work.ids.doi ? `https://doi.org/${work.ids.doi}` : null));
  // The library keeps OpenAlex and PubMed records only; a record from another index cannot be saved yet.
  const savable = isSavedWorkId(work.id);
  const date = work.date
    ? new Intl.DateTimeFormat(i18n.language, { dateStyle: 'long', timeZone: 'UTC' }).format(new Date(work.date))
    : work.year
      ? String(work.year)
      : null;
  return (
    <>
      <header className="rr-pagehead wk-head">
        <Trail steps={[{ label: t('rr-nav-search', { defaultValue: 'Search' }), to: '/rmh-research/search' }, { label: work.title.slice(0, 60) }]} />
        <div className="rr-tags">
          <FieldChip field={work.field} link />
          {work.type ? <span className="rr-label">{work.type.replace(/-/g, ' ')}</span> : null}
          {work.locations.isOpenAccess ? <OaMark pdf={!!pdf} /> : null}
        </div>
        <h1 className="rr-h1 wk-title rr-src">{work.title}</h1>
        <p className="wk-byline">
          <Byline work={work} limit={12} />
        </p>
        <p className="rr-meta wk-venue">
          {[work.venue, date, work.publisher].filter(Boolean).join(' · ')}
        </p>
        {work.retracted ? (
          <div className="rr-notice rr-notice--danger" role="note">
            <AlertIcon />
            <p>{t('rr-wk-retracted', { defaultValue: 'This paper has been retracted.' })}</p>
          </div>
        ) : null}
        <div className="rr-actions">
          {readable ? (
            <Link to="/rmh-research/read/$paperId" params={{ paperId: work.id }} className="rr-btn rr-btn--primary rr-btn--lg">
              <PdfIcon />
              {t('rr-wk-read', { defaultValue: 'Read it here' })}
            </Link>
          ) : null}
          {landing ? (
            <a className={`rr-btn${readable ? '' : ' rr-btn--primary'} rr-btn--lg`} href={landing} target="_blank" rel="noopener">
              <ExternalIcon />
              {fromArxiv ? t('rr-wk-arxiv-host', { defaultValue: 'Read at arXiv' }) : t('rr-wk-landing', { defaultValue: 'Publisher page' })}
            </a>
          ) : null}
          {savable ? <SaveButton workId={work.id} size="lg" /> : null}
          {pdf ? (
            <a className="rr-btn rr-btn--quiet" href={pdf} target="_blank" rel="noopener">
              {t('rr-wk-pdf-host', { defaultValue: 'The PDF at its host' })}
            </a>
          ) : null}
        </div>
      </header>

      <div className="rr-split wk-body">
        <div className="wk-main">
          <section aria-labelledby="wk-abstract" className="wk-section">
            <h2 id="wk-abstract" className="rr-label">
              {t('rr-wk-abstract', { defaultValue: 'Abstract' })}
            </h2>
            <Abstract text={work.abstract} />
          </section>
          {work.topics.length || work.keywords.length ? (
            <section aria-labelledby="wk-topics" className="wk-section">
              <h2 id="wk-topics" className="rr-label">
                {t('rr-wk-topics', { defaultValue: 'Topics' })}
              </h2>
              <ul className="rr-chips">
                {work.topics.map((tp) => (
                  <li key={tp.id}>
                    <Link to="/rmh-research/search" search={{ q: tp.name }} className="rr-chip rr-src">
                      {tp.name}
                    </Link>
                  </li>
                ))}
                {work.keywords.slice(0, 8).map((k) => (
                  <li key={k}>
                    <Link to="/rmh-research/search" search={{ q: k }} className="rr-chip rr-src">
                      {k}
                    </Link>
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
          <Citations work={work} />
        </div>
        <aside className="wk-rail rr-sticky">
          <section className="rr-panel rr-panel--ink wk-count" aria-labelledby="wk-count">
            <h2 id="wk-count" className="rr-label">
              {t('rr-wk-cited-by', { defaultValue: 'Cited by' })}
            </h2>
            <p className="rr-big-num">{num(work.citedBy)}</p>
            {work.citesByYear.length > 1 ? <YearRuler years={work.citesByYear} /> : null}
          </section>
          <Versions versions={work.versions ?? []} />
          <CitePanel rec={rec} />
          {savable ? <SaveControl workId={work.id} withToggle={false} /> : null}
          <Identifiers work={work} />
          <SourceCredits used={[work.source]} provenance={work.provenance} arxivId={work.ids.arxiv} />
        </aside>
      </div>
    </>
  );
}

export default function WorkPage() {
  const { t } = useTranslation('c-rmh-research');
  const address = usePaperAddress();
  const q = useQuery(workQueryOptions(address));
  return (
    <div className="rr-wrap wk">
      {q.isPending ? (
        <div className="rr-pagehead">
          <span className="rr-skel" style={{ width: '30%' }} />
          <span className="rr-skel" style={{ width: '80%', height: 48 }} />
          <span className="rr-skel" style={{ width: '50%' }} />
        </div>
      ) : q.isError ? (
        <div className="rr-pagehead">
          <Trail steps={[{ label: t('rr-nav-search', { defaultValue: 'Search' }), to: '/rmh-research/search' }]} />
          {q.error instanceof HttpError && q.error.status === 404 ? (
            <div className="rr-empty">
              <p className="rr-empty-title">{t('rr-wk-missing', { defaultValue: 'No index knows this paper.' })}</p>
              <Link to="/rmh-research/search" className="rr-btn">
                {t('rr-nav-search', { defaultValue: 'Search' })}
              </Link>
            </div>
          ) : q.error instanceof HttpError && q.error.status === 503 ? (
            <SourceError onRetry={() => void q.refetch()}>
              {t('rr-wk-source-down', { defaultValue: 'The indexes did not answer. Try again in a minute.' })}
            </SourceError>
          ) : (
            <SourceError onRetry={() => void q.refetch()} />
          )}
        </div>
      ) : (
        <WorkBody work={q.data.work} />
      )}
    </div>
  );
}
