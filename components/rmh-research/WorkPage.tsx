/**
 * /rmh-research/paper/$paperId and /rmh-research/paper/doi/$: one paper, as the indexes hold it (kind a, an object).
 * The top band runs 8 + 4. The object: the concepts it falls under, the kind line, the title, the byline, the venue and
 * the actions as words (Read it here, Cite, Keep). The apparatus: its names (each identifier a name of one work, with
 * ≡), the witnesses to how many works cite it (counts that should agree, with ≠ where they do not), and how to cite
 * it. Below: the folio (its text with its sources in the glosses, or its commentary), what RMH worked out, its time
 * and the concepts it falls under. OpenAlex first; Crossref, DataCite, arXiv and PubMed hold the papers OpenAlex does
 * not, and the sources panel names which index gave each part.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { Link, useParams } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { toCiteRecord } from '@/lib/rmh-research/cite-record';
import { isSavedWorkId } from '@/lib/rmh-research/library/model';
import { workQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { arxivAbsUrl, SOURCES } from '@/lib/rmh-research/scholar/sources';
import type { Work, WorkVersion } from '@/lib/rmh-research/scholar/types';
import { HttpError } from '@/lib/http';
import { CitePanel } from './CitePanel';
import { NeighboursPanel } from './NeighboursPanel';
import { CopiesPanel, NoticeBanner, NoticesPanel } from './RecordChecks';
import { Dock, FallsUnder, Trail } from './chrome';
import { useFieldNames } from './labels';
import { ExternalIcon, ReadIcon, CiteIcon } from './icons';
import { doiAddressFromSplat } from './paper-link';
import { Address, Branch, KindMark, Same, sectionId, Tee, Tree, Witnesses, type Witness } from './notation';
import { Byline, OaMark, PaperA, SourceError } from './rows';
import { KeepButton, SaveControl } from './SaveControl';
import { SourceCredits } from './SourceCredits';
import { Folio } from './Folio';
import { ItsTime } from './ItsTime';
import { WorkedOut } from './WorkedOut';
import { useCitationLists } from './work-data';
import { Plate } from './Plate';
import { fieldById } from '@/lib/rmh-research/scholar/fields';
import AbstractMarks from './AbstractMarks';

/** The paper's address from whichever route rendered the page: `$paperId`, or the DOI splat route's segments. */
function usePaperAddress(): string {
  const params: { paperId?: string; _splat?: string } = useParams({ strict: false });
  return params.paperId ?? doiAddressFromSplat(params._splat);
}

/** A name with its Copy word; the word says "Copied" for a moment, and the button's name says which name it copies. */
function CopyName({ value }: { value: string }) {
  const { t } = useTranslation('c-rmh-research');
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      className="wk-word wk-copy"
      aria-label={t('rr-copy-id', { defaultValue: 'Copy {{id}}', id: value })}
      onClick={() => {
        void navigator.clipboard?.writeText(value).then(() => {
          setDone(true);
          setTimeout(() => setDone(false), 1600);
        });
      }}
    >
      {done ? t('rr-copied', { defaultValue: 'Copied' }) : t('rr-copy', { defaultValue: 'Copy' })}
    </button>
  );
}

/** 1.1 Its names: each identifier is a name of the same work, set after the first with ≡. */
function ItsNames({ work }: { work: Work }) {
  const { t } = useTranslation('c-rmh-research');
  const rows: { k: string; v: string; href: string }[] = [];
  if (work.ids.openalex) rows.push({ k: 'OpenAlex', v: work.ids.openalex, href: `https://openalex.org/${work.ids.openalex}` });
  if (work.ids.doi) rows.push({ k: 'DOI', v: work.ids.doi, href: `https://doi.org/${work.ids.doi}` });
  if (work.ids.pmid) rows.push({ k: 'PMID', v: work.ids.pmid, href: `https://pubmed.ncbi.nlm.nih.gov/${work.ids.pmid}/` });
  if (work.ids.pmcid) rows.push({ k: 'PMCID', v: work.ids.pmcid, href: `https://www.ncbi.nlm.nih.gov/pmc/articles/${work.ids.pmcid}/` });
  if (work.ids.arxiv) rows.push({ k: 'arXiv', v: work.ids.arxiv, href: `https://arxiv.org/abs/${work.ids.arxiv}` });
  const first = rows[0];
  const title = t('rr-wk-names', { defaultValue: 'Its names' });
  return (
    <section id={sectionId('1.1')} className="wk-panel" aria-labelledby="wk-names-h">
      <div className="rr-addressed">
        <Address n="1.1" title={title} />
        <h2 id="wk-names-h" className="wk-h">
          {title}
        </h2>
      </div>
      <dl className="wk-names">
        {rows.map((r, i) => {
          const name = (
            <a className="rr-id" href={r.href} target="_blank" rel="noopener">
              {r.v}
            </a>
          );
          return (
            <div key={r.k} className="wk-name">
              <dt>{r.k}</dt>
              <dd>{i === 0 || !first ? <bdi dir="ltr">{name}</bdi> : <Same left={<span className="rr-id">{first.v}</span>} right={name} />}</dd>
              <CopyName value={r.v} />
            </div>
          );
        })}
      </dl>
      {rows.length > 1 ? <p className="wk-gloss-note">{t('rr-wk-names-note', { defaultValue: 'Each is a name of the same work. Any of them opens this page.' })}</p> : null}
    </section>
  );
}

/** A = the record's own count, B = the citations call's total where it was fetched, C = the sum of its counts by year. */
function useWitnesses(work: Work, readAt: string | null, citing: { data?: { mode: string; total: number } | undefined; dataUpdatedAt: number }): Witness[] {
  const { t } = useTranslation('c-rmh-research');
  const out: Witness[] = [];
  const provenanceOc = work.citedBySource === 'opencitations' || work.provenance?.citedBy === 'opencitations';
  const own = work.source === 'openalex' || work.citedBySource != null;
  out.push({
    siglum: 'A',
    value: own || provenanceOc ? work.citedBy : null,
    source: provenanceOc
      ? t('rr-wk-wit-oc', { defaultValue: 'counted by OpenCitations' })
      : t('rr-wk-wit-record', { defaultValue: 'on its {{source}} record', source: SOURCES[work.citedBySource && work.citedBySource !== 'opencitations' ? work.citedBySource : work.source].name }),
    readAt,
  });
  if (work.source === 'openalex' && citing.data?.mode === 'full') {
    out.push({
      siglum: 'B',
      value: citing.data.total,
      source: t('rr-wk-wit-b', { defaultValue: 'in the citations index' }),
      readAt: citing.dataUpdatedAt ? new Date(citing.dataUpdatedAt).toISOString() : readAt,
    });
  }
  if (work.source === 'openalex' && work.citesByYear.length > 0) {
    out.push({
      siglum: 'C',
      value: work.citesByYear.reduce((n, y) => n + y.count, 0),
      source: t('rr-wk-wit-c', { defaultValue: 'summed by year' }),
      readAt,
    });
  }
  return out;
}

/** The paper's versions: its preprint, its published article, a copy elsewhere. Each links to its own page. */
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
    <section className="wk-panel wk-versions" aria-labelledby="wk-versions">
      <h2 id="wk-versions" className="wk-h">
        {t('rr-wk-versions', { defaultValue: 'Versions' })}
      </h2>
      <ul className="wk-version-list">
        {versions.map((v, i) => (
          <li key={`${v.id || v.url || v.doi || ''}-${i}`} className="wk-version">
            <span className="wk-pre">{kindLabel(v)}</span>
            <PaperA id={v.id} landing={v.url ?? (v.doi ? `https://doi.org/${v.doi}` : null)} className="wk-version-link rr-src">
              {[v.venue ?? SOURCES[v.source].name, v.year].filter(Boolean).join(', ')}
            </PaperA>
          </li>
        ))}
      </ul>
    </section>
  );
}

/**
 * The versions not already listed as copies: with more than one copy the Copies panel lists each OpenAlex location,
 * so Versions keeps only what it adds (a version with a page of its own here, or one from another index).
 */
function versionsBeside(work: Work): WorkVersion[] {
  const versions = work.versions ?? [];
  const copies = work.copies ?? [];
  if (copies.length < 2) return versions;
  const listed = new Set(copies.flatMap((c) => [c.landingUrl, c.pdfUrl]).filter((u): u is string => !!u));
  return versions.filter((v) => !!v.id || !v.url || !listed.has(v.url));
}

/** 2 Its text: the abstract in the stated hand, bar and stroke. PubMed's structured abstracts keep their paragraphs.
 *  Members can mark its finding phrases in place (`AbstractMarks`). */
function ItsText({ work }: { work: Work }) {
  const { t } = useTranslation('c-rmh-research');
  const title = t('rr-wk-abstract', { defaultValue: 'Abstract' });
  return (
    <section id={sectionId('2')} className="wk-text" aria-labelledby="wk-abstract-h">
      <div className="rr-addressed">
        <Address n="2" title={title} />
        <h2 id="wk-abstract-h" className="wk-h">
          {title}
          <span className="wk-h__note">{t('rr-wk-stated-by', { defaultValue: 'stated by the authors' })}</span>
        </h2>
      </div>
      {work.abstract ? (
        <AbstractMarks abstract={work.abstract} />
      ) : (
        <p className="wk-none">{t('rr-wk-no-abstract', { defaultValue: 'The sources hold no abstract for this paper.' })}</p>
      )}
    </section>
  );
}

/** 6 What it falls under: the concepts as a tree, each branch a search. Keywords are searches too. */
function FallsUnderTree({ work }: { work: Work }) {
  const { t } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  const topic = work.topics[0];
  const anchor = topic?.name ?? work.title;
  const field = work.field ?? topic?.field ?? null;
  const fieldDef = field ? fieldById(field.id) : null;
  const title = t('rr-wk-falls', { defaultValue: 'What it falls under' });
  const kindType = work.kind && work.kind !== 'other' ? work.kind : undefined;
  return (
    <section id={sectionId('6')} className="wk-falls" aria-labelledby="wk-falls-h">
      <div className="rr-addressed">
        <Address n="6" title={title} />
        <h2 id="wk-falls-h" className="wk-h">
          {title}
        </h2>
      </div>
      <div className="wk-falls__body">
        <p className="wk-falls__root">
          <Tee />
          <span className="rr-src">{work.title}</span>
        </p>
        <Tree className="wk-falls__tree" lead aria-labelledby="wk-falls-h">
          {field && fieldDef ? (
            <Branch>
              <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: fieldDef.slug }} className="wk-fu">
                <span className="wk-pre">{t('rr-wk-fu-field', { defaultValue: 'field' })}</span> <bdi>{names.field(field)}</bdi>
              </Link>
            </Branch>
          ) : null}
          {topic?.subfield ? (
            <Branch>
              <Link to="/rmh-research/search" search={{ q: topic.subfield }} className="wk-fu">
                <span className="wk-pre">{t('rr-wk-fu-subfield', { defaultValue: 'subfield' })}</span> <bdi>{topic.subfield}</bdi>
              </Link>
            </Branch>
          ) : null}
          {work.topics.slice(0, 4).map((tp) => (
            <Branch key={tp.id}>
              <Link to="/rmh-research/search" search={{ q: tp.name }} className="wk-fu">
                <span className="wk-pre">{t('rr-wk-fu-topic', { defaultValue: 'topic' })}</span> <bdi>{tp.name}</bdi>
              </Link>
              {/^T\d{1,6}$/.test(tp.id) ? (
                <Link to="/rmh-research/topics" search={{ pick: tp.id }} className="wk-fu wk-fu--topic">
                  {t('rr-wk-fu-topic-papers', { defaultValue: 'papers in this topic' })}
                </Link>
              ) : null}
            </Branch>
          ))}
          {work.type ? (
            <Branch>
              <Link to="/rmh-research/search" search={{ q: anchor, ...(kindType ? { type: kindType } : {}) }} className="wk-fu">
                <span className="wk-pre">{t('rr-wk-fu-kind', { defaultValue: 'kind' })}</span> <bdi>{work.type.replace(/-/g, ' ')}</bdi>
              </Link>
            </Branch>
          ) : null}
          {work.year ? (
            <Branch>
              <Link to="/rmh-research/search" search={{ q: anchor, from: work.year, to: work.year }} className="wk-fu">
                <span className="wk-pre">{t('rr-wk-fu-year', { defaultValue: 'year' })}</span> <span className="rr-num">{work.year}</span>
              </Link>
            </Branch>
          ) : null}
          {work.locations.isOpenAccess ? (
            <Branch>
              <Link to="/rmh-research/search" search={{ q: anchor, oa: '1' }} className="wk-fu">
                <span className="wk-pre">{t('rr-wk-fu-access', { defaultValue: 'access' })}</span>{' '}
                <bdi>{work.locations.oaStatus ?? t('rr-wk-fu-open', { defaultValue: 'open' })}</bdi>
              </Link>
            </Branch>
          ) : (
            <Branch not>
              <span className="wk-fu wk-fu--plain">
                <span className="wk-pre">{t('rr-wk-fu-access', { defaultValue: 'access' })}</span> {t('rr-wk-fu-open-word', { defaultValue: 'open access' })}
              </span>
            </Branch>
          )}
        </Tree>
        {work.keywords.length ? (
          <p className="wk-kw">
            <span className="wk-pre">{t('rr-wk-fu-keywords', { defaultValue: 'keywords' })}</span>{' '}
            {work.keywords.slice(0, 8).map((k, i) => (
              <span key={k}>
                {i > 0 ? ' · ' : ''}
                <Link to="/rmh-research/search" search={{ q: k }} className="wk-kwlink rr-src">
                  {k}
                </Link>
              </span>
            ))}
          </p>
        ) : null}
      </div>
    </section>
  );
}

function focusCite() {
  const el = document.getElementById(sectionId('1.3'));
  if (!el) return;
  const reduce = document.documentElement.dataset.jellyMotion === 'still' || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  el.scrollIntoView({ behavior: reduce ? 'auto' : 'smooth', block: 'start' });
  el.querySelector<HTMLElement>('[data-cite-focus]')?.focus({ preventScroll: true });
}

function WorkBody({ work, readAt }: { work: Work; readAt: string | null }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  const pdf = work.locations.pdfUrl;
  const readable = work.locations.readable;
  const rec = useMemo(() => toCiteRecord(work), [work]);
  const fromArxiv = work.source === 'arxiv';
  const arxivId = work.ids.arxiv;
  const landing = fromArxiv && arxivId ? arxivAbsUrl(arxivId) : (work.locations.landingUrl ?? (work.ids.doi ? `https://doi.org/${work.ids.doi}` : null));
  // A copy the reader cannot open here is read at its host: arXiv first where the paper has an arXiv id.
  const arxivUrl = arxivId ? arxivAbsUrl(arxivId) : null;
  const host = readable ? null : (arxivUrl ?? landing);
  const hostIsArxiv = !!host && host === arxivUrl;
  const second = readable ? landing : hostIsArxiv && landing && !/arxiv\.org/i.test(landing) ? landing : null;
  const savable = isSavedWorkId(work.id);
  const lists = useCitationLists(work);
  const witnesses = useWitnesses(work, readAt, lists.citing);
  const date = work.date
    ? new Intl.DateTimeFormat(i18n.language, { dateStyle: 'long', timeZone: 'UTC' }).format(new Date(work.date))
    : work.year
      ? String(work.year)
      : null;
  const topic = work.topics[0];
  const field = work.field ?? topic?.field ?? null;
  const fieldDef = field ? fieldById(field.id) : null;

  // The phone dock shows once the inline actions have left the screen.
  const actions = useRef<HTMLDivElement>(null);
  const [away, setAway] = useState(false);
  useEffect(() => {
    const el = actions.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(([e]) => setAway(!!e && !e.isIntersecting), { threshold: 0 });
    io.observe(el);
    return () => io.disconnect();
  }, []);

  const kindWords = [work.type ? work.type.replace(/-/g, ' ') : null, work.year ? String(work.year) : null].filter(Boolean).join(' · ');
  const readLabel = hostIsArxiv ? t('rr-wk-read-arxiv', { defaultValue: 'Read on arXiv' }) : t('rr-wk-landing', { defaultValue: 'Publisher page' });
  return (
    <>
      <div className="rr-wrap wk-top">
        <FallsUnder>
          {field && fieldDef ? (
            <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: fieldDef.slug }}>
              {names.field(field)}
            </Link>
          ) : null}
          {topic?.subfield ? (
            <Link to="/rmh-research/search" search={{ q: topic.subfield }}>
              {topic.subfield}
            </Link>
          ) : null}
          {topic ? (
            <Link to="/rmh-research/search" search={{ q: topic.name }}>
              {topic.name}
            </Link>
          ) : null}
        </FallsUnder>

        <div className="wk-band">
          <header className="wk-object">
            <KindMark kind="object" detail={kindWords ? <span className="rr-num">{kindWords}</span> : undefined} />
            <NoticeBanner work={work} />
            <h1 className="wk-title rr-src" data-rr-judge={work.title || undefined}>
              {work.title}
            </h1>
            <p className="wk-byline">
              <Byline work={work} limit={12} />
            </p>
            <p className="wk-venue">{[work.venue, date, work.publisher].filter(Boolean).join(' · ')}</p>
            <div className="wk-tags">{work.locations.isOpenAccess ? <OaMark pdf={!!pdf} /> : null}</div>
            <div className="wk-acts" ref={actions}>
              {readable ? (
                <Link to="/rmh-research/read/$paperId" params={{ paperId: work.id }} className="rr-btn rr-btn--primary rr-btn--lg">
                  <ReadIcon />
                  {t('rr-wk-read', { defaultValue: 'Read it here' })}
                </Link>
              ) : host ? (
                <a className="rr-btn rr-btn--primary rr-btn--lg" href={host} target="_blank" rel="noopener">
                  <ReadIcon />
                  {readLabel}
                </a>
              ) : null}
              <button type="button" className="rr-btn rr-btn--lg" onClick={focusCite}>
                <CiteIcon />
                {t('rr-wk-cite', { defaultValue: 'Cite' })}
              </button>
              {savable ? <KeepButton workId={work.id} rec={rec} size="lg" /> : null}
              {second ? (
                <a className="rr-btn rr-btn--lg" href={second} target="_blank" rel="noopener">
                  <ExternalIcon />
                  {/arxiv\.org/i.test(second) ? t('rr-wk-read-arxiv', { defaultValue: 'Read on arXiv' }) : t('rr-wk-landing', { defaultValue: 'Publisher page' })}
                </a>
              ) : null}
              {pdf ? (
                <a className="rr-btn rr-btn--quiet rr-btn--lg" href={pdf} target="_blank" rel="noopener">
                  {t('rr-wk-pdf-host', { defaultValue: 'The PDF at its host' })}
                </a>
              ) : null}
            </div>
          </header>

          <aside className="wk-apparatus" aria-label={t('rr-wk-apparatus', { defaultValue: 'Names, counts and citation' })}>
            <ItsNames work={work} />
            <section id={sectionId('1.2')} className="wk-panel" aria-labelledby="wk-count-h">
              <div className="rr-addressed">
                <Address n="1.2" title={t('rr-wk-count', { defaultValue: 'How many works cite it' })} />
                <h2 id="wk-count-h" className="wk-h">
                  {t('rr-wk-count', { defaultValue: 'How many works cite it' })}
                </h2>
              </div>
              <Witnesses witnesses={witnesses} aria-labelledby="wk-count-h" />
            </section>
            <NoticesPanel work={work} />
            <CitePanel rec={rec} address="1.3" />
          </aside>
          <Plate placement="paper" className="wk-plate" />
        </div>
      </div>

      <div className="rr-wrap wk-below">
        <Folio work={work} lists={lists} text={<><ItsText work={work} /><WorkedOut work={work} witnesses={witnesses} /></>} />
        <ItsTime work={work} hasB={witnesses.some((w) => w.siglum === 'B')} />
        <FallsUnderTree work={work} />
        <NeighboursPanel workId={work.id} />
        <div className="wk-foot">
          <CopiesPanel copies={work.copies ?? []} workId={work.id} readable={readable} />
          <Versions versions={versionsBeside(work)} />
          {savable ? <SaveControl workId={work.id} withToggle={false} /> : null}
          <SourceCredits used={[work.source]} provenance={work.provenance} arxivId={work.ids.arxiv} />
        </div>
      </div>

      <Dock shown={away} label={t('rr-wk-dock', { defaultValue: 'Actions' })}>
        {readable ? (
          <Link to="/rmh-research/read/$paperId" params={{ paperId: work.id }}>
            <ReadIcon />
            {t('rr-wk-read-short', { defaultValue: 'Read' })}
          </Link>
        ) : host ? (
          <a href={host} target="_blank" rel="noopener">
            <ReadIcon />
            {t('rr-wk-read-short', { defaultValue: 'Read' })}
          </a>
        ) : null}
        <button type="button" onClick={focusCite}>
          <CiteIcon />
          {t('rr-wk-cite', { defaultValue: 'Cite' })}
        </button>
        {savable ? (
          <div className="wk-dock-keep">
            <KeepButton workId={work.id} rec={rec} />
          </div>
        ) : null}
      </Dock>
    </>
  );
}

export default function WorkPage() {
  const { t } = useTranslation('c-rmh-research');
  const address = usePaperAddress();
  const q = useQuery(workQueryOptions(address));
  return (
    <div className="wk">
      {q.isPending ? (
        <div className="rr-wrap wk-top">
          <div className="rr-pagehead">
            <span className="rr-skel" style={{ width: '30%' }} />
            <span className="rr-skel" style={{ width: '80%', height: 48 }} />
            <span className="rr-skel" style={{ width: '50%' }} />
          </div>
        </div>
      ) : q.isError ? (
        <div className="rr-wrap wk-top">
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
        </div>
      ) : (
        <WorkBody work={q.data.work} readAt={q.dataUpdatedAt ? new Date(q.dataUpdatedAt).toISOString() : null} />
      )}
    </div>
  );
}
