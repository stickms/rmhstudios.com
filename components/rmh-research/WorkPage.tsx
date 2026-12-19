/**
 * /rmh-research/paper/$paperId and /rmh-research/paper/doi/$: one paper, as the indexes hold it, set as a record sheet.
 * The placard says what it is (kind, title, authors, venue, stamps) and puts its acts on one line: read it, cite it,
 * keep it. The parts follow against their labels: any notice, the abstract, the record (identifiers, field, topics,
 * counts, licence, copies), how to cite it, its references and the papers that cite it as plain lists, its years,
 * related papers for members, the reader's own copy once kept, and the sources. OpenAlex first; Crossref, DataCite,
 * arXiv and PubMed hold the papers OpenAlex does not, and the Sources part names which index gave each part.
 */
import { Fragment, useMemo, useState, type ReactNode, type Ref } from 'react';
import { Link, useParams } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { toCiteRecord } from '@/lib/rmh-research/cite-record';
import { isSavedWorkId } from '@/lib/rmh-research/library/model';
import { citationsQueryOptions, workQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { arxivAbsUrl, SOURCES } from '@/lib/rmh-research/scholar/sources';
import type { Work, WorkSummary, WorkVersion } from '@/lib/rmh-research/scholar/types';
import type { WorkListResponse } from '@/lib/rmh-research/scholar.contract';
import { HttpError } from '@/lib/http';
import { motionStill } from '@/lib/appearance/prefs';
import { fieldById } from '@/lib/rmh-research/scholar/fields';
import AbstractMarks from './AbstractMarks';
import { CitePanel } from './CitePanel';
import { useFig } from './fig';
import { useFieldNames } from './labels';
import { NeighboursPanel } from './NeighboursPanel';
import { doiAddressFromSplat, paperTarget } from './paper-link';
import { Act, Stamp } from './paper/controls';
import { Bars, Empty, Failed, Loading, PaperRow, Record as RecordList, Rows, type RecordRow } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { CopiesPanel, NoticesPart, useLicenceWord, useNoticeRow, useNoticeStamp } from './RecordChecks';
import { BrowserShelfEditor, KeepButton, ShelfEditor, SignInToKeep, useBrowserKeep, useSavedPaper } from './SaveControl';
import { SourceCredits } from './SourceCredits';
import { nextUtcMidnight, useLocalTime } from './shared';
import { useCitationLists, useWorkTime } from './work-data';

const NS = 'c-rmh-research';
const FIRST_ROWS = 10;

/** The paper's address from whichever route rendered the page: `$paperId`, or the DOI splat route's segments. */
function usePaperAddress(): string {
  const params: { paperId?: string; _splat?: string } = useParams({ strict: false });
  return params.paperId ?? doiAddressFromSplat(params._splat);
}

const upper = (s: string) => (s ? s.charAt(0).toUpperCase() + s.slice(1) : s);

/** The authors, each a link to their page, up to twelve; then "and N more", or "et al." where the source cut the list. */
function Authors({ work }: { work: Work }) {
  const { t, i18n } = useTranslation(NS);
  const fig = useFig();
  const shown = work.authors.slice(0, 12);
  const left = work.authors.length - shown.length;
  const sep = /^ar(?:-|$)/i.test(i18n.language) ? '\u060c ' : ', ';
  if (!shown.length) return null;
  return (
    <span className="pp-wk-by">
      {shown.map((a, i) => (
        <span key={`${a.id ?? a.name}-${i}`}>
          {i > 0 ? sep : ''}
          {a.id ? (
            <Link to="/rmh-research/authors/$authorId" params={{ authorId: a.id }}>
              <bdi dir="auto">{a.name}</bdi>
            </Link>
          ) : (
            <bdi dir="auto">{a.name}</bdi>
          )}
        </span>
      ))}
      {left > 0
        ? ` ${t('pp-wk-and-more', { defaultValue: 'and {{n}} more', n: fig(left) })}`
        : work.moreAuthors
          ? ` ${t('rr-et-al', { defaultValue: 'et al.' })}`
          : ''}
    </span>
  );
}

/** A = the record's own count, B = the citations call's total where it was fetched, C = the sum of its counts by year. */
function useWitnesses(work: Work, citing: { data?: { mode: string; total: number } | undefined }): { value: number; source: string }[] {
  const { t } = useTranslation(NS);
  const out: { value: number; source: string }[] = [];
  const provenanceOc = work.citedBySource === 'opencitations' || work.provenance?.citedBy === 'opencitations';
  const own = work.source === 'openalex' || work.citedBySource != null;
  if (own || provenanceOc) {
    out.push({
      value: work.citedBy,
      source: provenanceOc
        ? t('rr-wk-wit-oc', { defaultValue: 'counted by OpenCitations' })
        : t('rr-wk-wit-record', { defaultValue: 'on its {{source}} record', source: SOURCES[work.citedBySource && work.citedBySource !== 'opencitations' ? work.citedBySource : work.source].name }),
    });
  }
  if (work.source === 'openalex' && citing.data?.mode === 'full') {
    out.push({ value: citing.data.total, source: t('rr-wk-wit-b', { defaultValue: 'in the citations index' }) });
  }
  if (work.source === 'openalex' && work.citesByYear.length > 0) {
    out.push({ value: work.citesByYear.reduce((n, y) => n + y.count, 0), source: t('rr-wk-wit-c', { defaultValue: 'summed by year' }) });
  }
  return out;
}

/** The paper's versions: its preprint, its published article, a copy elsewhere. Each links to its own page. */
function Versions({ versions }: { versions: readonly WorkVersion[] }) {
  const { t } = useTranslation(NS);
  if (!versions.length) return null;
  const kindLabel = (v: WorkVersion) =>
    v.kind === 'preprint'
      ? t('rr-wk-version-preprint', { defaultValue: 'Preprint' })
      : v.kind === 'published'
        ? t('rr-wk-version-published', { defaultValue: 'Published' })
        : SOURCES[v.source].name;
  return (
    <ul className="pp-wk-copies">
      {versions.map((v, i) => {
        const target = paperTarget(v.id, v.url ?? (v.doi ? `https://doi.org/${v.doi}` : null));
        const words = [v.venue ?? SOURCES[v.source].name, v.year].filter(Boolean).join(', ');
        return (
          <li key={`${v.id || v.url || v.doi || ''}-${i}`}>
            <span className="pp-wk-typed">{kindLabel(v)}</span>
            {target ? <Act {...target}>{words}</Act> : <span>{words}</span>}
          </li>
        );
      })}
    </ul>
  );
}

/**
 * The versions not already listed as copies: with more than one copy the copies list holds each OpenAlex location, so
 * Versions keeps only what it adds (a version with a page of its own here, or one from another index).
 */
function versionsBeside(work: Work): WorkVersion[] {
  const versions = work.versions ?? [];
  const copies = work.copies ?? [];
  if (copies.length < 2) return versions;
  const listed = new Set(copies.flatMap((c) => [c.landingUrl, c.pdfUrl]).filter((u): u is string => !!u));
  return versions.filter((v) => !!v.id || !v.url || !listed.has(v.url));
}

function IdLink({ value, href }: { value: string; href: string }) {
  return (
    <a className="pp-wk-link" href={href} target="_blank" rel="noopener noreferrer">
      <bdi dir="ltr">{value}</bdi>
    </a>
  );
}

/** The Record: identifiers, kind, field, topics, keywords, counts, licence, copies. Each row only when there is something to say. */
function PaperRecord({
  work,
  witnesses,
  member,
  readable,
}: {
  work: Work;
  witnesses: { value: number; source: string }[];
  member: boolean;
  readable: boolean;
}) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const names = useFieldNames();
  const licenceWord = useLicenceWord();
  const noticeRow = useNoticeRow(work);
  const topic = work.topics[0];
  const field = work.field ?? topic?.field ?? null;
  const fieldDef = field ? fieldById(field.id) : null;
  const rows: RecordRow[] = [];
  const { ids } = work;
  if (ids.doi) rows.push({ label: 'DOI', value: <IdLink value={ids.doi} href={`https://doi.org/${ids.doi}`} />, copy: ids.doi });
  if (ids.pmid) rows.push({ label: 'PMID', value: <IdLink value={ids.pmid} href={`https://pubmed.ncbi.nlm.nih.gov/${ids.pmid}/`} />, copy: ids.pmid });
  if (ids.pmcid) rows.push({ label: 'PMCID', value: <IdLink value={ids.pmcid} href={`https://www.ncbi.nlm.nih.gov/pmc/articles/${ids.pmcid}/`} />, copy: ids.pmcid });
  if (ids.arxiv) rows.push({ label: 'arXiv', value: <IdLink value={ids.arxiv} href={`https://arxiv.org/abs/${ids.arxiv}`} />, copy: ids.arxiv });
  if (ids.openalex) rows.push({ label: 'OpenAlex', value: <IdLink value={ids.openalex} href={`https://openalex.org/${ids.openalex}`} />, copy: ids.openalex });
  if (work.type) rows.push({ label: t('pp-wk-type', { defaultValue: 'Type' }), value: upper(work.type.replace(/-/g, ' ')) });
  if (field && fieldDef) {
    rows.push({
      label: t('pp-wk-field', { defaultValue: 'Field' }),
      value: (
        <Act to="/rmh-research/fields/$fieldId" params={{ fieldId: fieldDef.slug }}>
          <bdi>{names.field(field)}</bdi>
        </Act>
      ),
    });
  }
  if (work.topics.length) {
    rows.push({
      label: t('pp-wk-topics', { defaultValue: 'Topics' }),
      value: (
        <ul className="pp-wk-topics">
          {work.topics.slice(0, 4).map((tp) => (
            <li key={tp.id}>
              <Act to="/rmh-research/search" search={{ q: tp.name }}>
                <bdi dir="auto">{tp.name}</bdi>
              </Act>
              {member && /^T\d{1,6}$/.test(tp.id) ? (
                <Act to="/rmh-research/topics" search={{ pick: tp.id }}>
                  {t('pp-wk-topic-papers', { defaultValue: 'Papers in this topic' })}
                </Act>
              ) : null}
            </li>
          ))}
        </ul>
      ),
    });
  }
  if (work.keywords.length) {
    rows.push({
      label: t('pp-wk-keywords', { defaultValue: 'Keywords' }),
      value: (
        <ul className="pp-wk-keywords">
          {work.keywords.slice(0, 8).map((k) => (
            <li key={k}>
              <Act to="/rmh-research/search" search={{ q: k }}>
                <bdi dir="auto">{k}</bdi>
              </Act>
            </li>
          ))}
        </ul>
      ),
    });
  }
  if (witnesses.length) {
    rows.push({
      label: t('pp-wk-cited-by', { defaultValue: 'Cited by' }),
      value: (
        <ul className="pp-wk-counts">
          {witnesses.map((w, i) => (
            <li key={i}>
              <span className="pp-wk-typed">{fig(w.value)}</span> {w.source}
            </li>
          ))}
        </ul>
      ),
    });
  }
  const free = (work.copies ?? []).find((c) => c.free && c.licence);
  if (free) rows.push({ label: t('pp-wk-licence', { defaultValue: 'Licence' }), value: licenceWord(free.licence) });
  const versions = versionsBeside(work);
  if ((work.copies?.length ?? 0) >= 2 || versions.length) {
    rows.push({
      label: t('pp-wk-copies', { defaultValue: 'Other copies and versions' }),
      value: (
        <>
          <CopiesPanel copies={work.copies ?? []} workId={work.id} readable={readable} />
          <Versions versions={versions} />
        </>
      ),
    });
  }
  if (noticeRow) rows.push(noticeRow);
  return <RecordList rows={rows} />;
}

/** A row of a citation list: title, authors, a typed line, "Read here" where the site may serve the copy. */
function ListRow({ w }: { w: WorkSummary }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const link = paperTarget(w.id, w.locations.landingUrl) ?? { to: '/rmh-research/search', search: { q: w.title } };
  const readable = w.locations.readable && /^W\d+$/i.test(w.id);
  return (
    <PaperRow
      arrived
      title={w.title || t('rr-untitled', { defaultValue: 'Untitled' })}
      link={link}
      authors={w.authors.map((a) => a.name)}
      moreAuthors={w.moreAuthors}
      line={[w.year, w.venue, t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(w.citedBy) })].filter(Boolean).join(' · ')}
      read={readable ? { to: '/rmh-research/read/$paperId', params: { paperId: w.id } } : null}
    />
  );
}

/** A later page of one list, fetched when "Show more" is pressed. */
function MoreRows({ id, dir, page }: { id: string; dir: 'cited-by' | 'references'; page: number }) {
  const { t } = useTranslation(NS);
  const q = useQuery(citationsQueryOptions(id, dir, page));
  if (q.isPending) {
    return (
      <li>
        <Loading lines={3} />
      </li>
    );
  }
  if (q.isError) {
    return (
      <li>
        <Failed onRetry={() => void q.refetch()}>{t('rr-source-error', { defaultValue: 'The index did not answer. It is usually back within a minute.' })}</Failed>
      </li>
    );
  }
  return (
    <>
      {q.data.results.map((w, i) => (
        <ListRow key={w.id || `${w.title}-${i}`} w={w} />
      ))}
    </>
  );
}

const MAX_LIST_PAGES = 50;

/**
 * The References or Cited by part: the first ten, most cited first, then the whole page and further pages on request.
 * Under a resting allowance nothing is asked for until the reader asks.
 */
function CitationPart({
  work,
  dir,
  query,
  held,
  onAsk,
  startRef,
}: {
  work: Work;
  dir: 'cited-by' | 'references';
  query: { data?: WorkListResponse | undefined; isPending: boolean; isError: boolean; refetch: () => unknown };
  held: boolean;
  onAsk: () => void;
  startRef?: Ref<HTMLDivElement>;
}) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const local = useLocalTime();
  const [all, setAll] = useState(false);
  const [more, setMore] = useState(0);
  const refs = dir === 'references';
  const data = query.data;
  // The top list's own total is the length of that list, not the paper's count.
  const own = refs ? work.referenceCount : work.citedBy;
  const total = data?.mode === 'top' ? own : (data?.total ?? own);
  const label = refs
    ? t('pp-wk-part-refs', { defaultValue: 'References, {{n}}', n: fig(total) })
    : t('pp-wk-part-cites', { defaultValue: 'Cited by, {{n}}', n: fig(total) });
  const results = data?.results ?? [];
  const shown = all ? results : results.slice(0, FIRST_ROWS);
  const perPage = data?.perPage ?? results.length;
  const pagesShown = 1 + more;
  const canMoreFirst = !all && (results.length > FIRST_ROWS || total > FIRST_ROWS);
  const canMorePages = all && data?.mode !== 'top' && perPage > 0 && pagesShown * perPage < total && pagesShown < MAX_LIST_PAGES;
  return (
    <Part label={label} id={refs ? 'references' : 'cited-by'} wide>
      <div ref={startRef}>
        {held ? (
          <Act onClick={onAsk}>
            {refs ? t('pp-wk-show-refs', { defaultValue: 'Show the references' }) : t('rr-wk-show-cites', { defaultValue: 'Show citing papers' })}
          </Act>
        ) : query.isPending ? (
          <Loading lines={4} />
        ) : query.isError ? (
          <Failed onRetry={() => void query.refetch()}>{t('rr-source-error', { defaultValue: 'The index did not answer. It is usually back within a minute.' })}</Failed>
        ) : results.length === 0 ? (
          <Empty>
            {refs
              ? t('rr-wk-no-refs', { defaultValue: 'The index lists no references for this paper.' })
              : t('rr-wk-no-cites', { defaultValue: 'No citing papers in the index yet.' })}
          </Empty>
        ) : (
          <>
            <p className="pp-wk-note" suppressHydrationWarning>
              {data?.mode === 'top'
                ? refs
                  ? t('rr-rs-works-top', {
                      defaultValue: 'The ten most cited papers. The full list returns after {{time}}.',
                      time: local(data.until ?? nextUtcMidnight()),
                    })
                  : t('rr-wk-cites-top', {
                      defaultValue: 'The ten most cited citing papers. The full list returns after {{time}}.',
                      time: local(data.until ?? nextUtcMidnight()),
                    })
                : refs
                  ? t('rr-wk-refs-lede', { defaultValue: 'It cites {{n}} works. The most cited first.', n: fig(total) })
                  : t('rr-wk-cites-lede', { defaultValue: '{{n}} works in the citations index. The most cited first.', n: fig(total) })}
            </p>
            <Rows label={label}>
              {shown.map((w, i) => (
                <ListRow key={w.id || `${w.title}-${i}`} w={w} />
              ))}
              {all ? Array.from({ length: more }, (_, i) => <MoreRows key={i + 2} id={work.id} dir={dir} page={i + 2} />) : null}
            </Rows>
            {canMoreFirst && data?.mode !== 'top' ? (
              <Act onClick={() => setAll(true)}>{t('pp-wk-more', { defaultValue: 'Show more' })}</Act>
            ) : null}
            {canMorePages ? <Act onClick={() => setMore((m) => m + 1)}>{t('pp-wk-more', { defaultValue: 'Show more' })}</Act> : null}
          </>
        )}
      </div>
    </Part>
  );
}

/** By year: the paper's references and the works that cite it, per publication year, on a scale each. */
function ByYear({ work }: { work: Work }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const local = useLocalTime();
  const time = useWorkTime(work);
  if (!time.open) return null;
  const data = time.q.data;
  const full = data?.mode === 'full' ? data : null;
  let body: ReactNode;
  if (full) {
    const years = new Map<number, { references: number; citing: number }>();
    for (const r of full.references) years.set(r.year, { references: r.count, citing: years.get(r.year)?.citing ?? 0 });
    for (const c of full.citing) years.set(c.year, { references: years.get(c.year)?.references ?? 0, citing: c.count });
    if (work.year != null && !years.has(work.year)) years.set(work.year, { references: 0, citing: 0 });
    const rows = [...years.entries()].sort((a, b) => a[0] - b[0]);
    body = (
      <Bars
        layout="up"
        scale="each"
        unit={t('pp-wk-unit-years', { defaultValue: 'Works per year' })}
        labelHeading={t('pp-wk-year', { defaultValue: 'Year' })}
        caption={t('pp-wk-year-cap', { defaultValue: 'OpenAlex, works by publication year. Each series is on its own scale.' })}
        format={fig}
        {...(work.year != null ? { mark: { label: String(work.year), text: t('pp-wk-published', { defaultValue: 'published' }) } } : {})}
        series={[
          { name: t('pp-wk-series-refs', { defaultValue: 'References' }), values: rows.map(([y, v]) => ({ label: String(y), value: v.references })) },
          { name: t('pp-wk-series-cites', { defaultValue: 'Cited by' }), values: rows.map(([y, v]) => ({ label: String(y), value: v.citing })) },
        ]}
      />
    );
  } else if (time.q.isPending && !time.held) {
    body = <Loading lines={3} />;
  } else if (time.held) {
    body = <Act onClick={time.ask}>{t('pp-wk-count-years', { defaultValue: 'Count the years' })}</Act>;
  } else {
    body = (
      <p className="pp-wk-note" suppressHydrationWarning>
        {data?.mode === 'uncounted' && data.until
          ? t('rr-wk-time-refused', { defaultValue: 'OpenAlex is resting. It can be counted after {{time}}.', time: local(data.until ?? nextUtcMidnight()) })
          : time.q.isError
            ? t('rr-wk-time-failed', { defaultValue: 'OpenAlex did not answer. Nothing is cached for this question.' })
            : t('rr-wk-time-none', { defaultValue: 'No index counts the time of this record.' })}
      </p>
    );
  }
  return (
    <Part label={t('pp-wk-part-years', { defaultValue: 'By year' })} id="by-year" wide>
      <div ref={time.ref}>{body}</div>
    </Part>
  );
}

/** Moves the reader to the Cite part and puts the focus on its first control. */
function focusCite() {
  const el = document.getElementById('cite');
  if (!el) return;
  el.scrollIntoView({ behavior: motionStill() ? 'auto' : 'smooth', block: 'start' });
  el.querySelector<HTMLElement>('[data-cite-focus] input:checked, [data-cite-focus] input')?.focus({ preventScroll: true });
}

function WorkBody({ work }: { work: Work }) {
  const { t, i18n } = useTranslation(NS);
  const { data: session } = useSession();
  const member = !!session?.session;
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
  const witnesses = useWitnesses(work, lists.citing);
  const stamp = useNoticeStamp(work);
  const saved = useSavedPaper(savable ? work.id : undefined);
  const local = useBrowserKeep(savable ? work.id : undefined);
  const date = work.date
    ? new Intl.DateTimeFormat(i18n.language, { dateStyle: 'long', timeZone: 'UTC' }).format(new Date(work.date))
    : work.year
      ? String(work.year)
      : null;
  const hostLabel = (url: string) =>
    /arxiv\.org/i.test(url) ? t('rr-wk-read-arxiv', { defaultValue: 'Read on arXiv' }) : t('rr-wk-landing', { defaultValue: 'Publisher page' });
  const citeAct = (primary: boolean) => (
    <Act primary={primary} onClick={focusCite}>
      {t('rr-wk-cite', { defaultValue: 'Cite' })}
    </Act>
  );
  // A kept paper opens where the reader left it, and the act says so.
  const resumeAt = readable ? (saved.signedIn ? saved.item?.lastPage : local?.page) : null;
  const readAct = readable ? (
    <Act primary to="/rmh-research/read/$paperId" params={{ paperId: work.id }}>
      {resumeAt && resumeAt > 1
        ? t('pp-pl-resume', { defaultValue: 'Resume on page {{n}}', n: new Intl.NumberFormat(i18n.language).format(resumeAt) })
        : t('rr-xrow-read', { defaultValue: 'Read here' })}
    </Act>
  ) : host ? (
    <Act primary href={host} external>
      {hostLabel(host)}
    </Act>
  ) : null;
  // Each item keeps its own direction: an Arabic date beside a Latin venue is two runs, not one scrambled line.
  const typedParts = [work.type ? upper(work.type.replace(/-/g, ' ')) : null, work.venue, date, work.publisher].filter(Boolean);
  const typed = typedParts.length
    ? typedParts.map((part, i) => (
        <Fragment key={i}>
          {i ? ' · ' : null}
          <bdi dir="auto">{part}</bdi>
        </Fragment>
      ))
    : null;
  const kept = saved.signedIn ? !!saved.item : !!local;

  return (
    <SheetBody>
      <SheetRecord
        kind={t('pp-wk-kind', { defaultValue: 'Paper' })}
        title={<bdi dir="auto">{work.title || t('rr-untitled', { defaultValue: 'Untitled' })}</bdi>}
        lines={work.authors.length ? [<Authors key="by" work={work} />] : []}
        typed={typed ?? undefined}
        stamps={
          work.locations.isOpenAccess || stamp ? (
            <>
              {work.locations.isOpenAccess ? <Stamp tone="note">{t('rr-oa', { defaultValue: 'Open access' })}</Stamp> : null}
              {stamp ? <Stamp tone={stamp.alert ? 'alert' : 'note'}>{stamp.word}</Stamp> : null}
            </>
          ) : undefined
        }
        first={readAct ?? citeAct(true)}
        actions={
          <>
            {readAct ? citeAct(false) : null}
            {savable ? <KeepButton workId={work.id} rec={rec} /> : null}
            {second ? (
              <Act href={second} external>
                {hostLabel(second)}
              </Act>
            ) : null}
            {pdf ? (
              <Act href={pdf} external>
                {t('pp-wk-pdf-host', { defaultValue: 'PDF at its host' })}
              </Act>
            ) : null}
          </>
        }
      />

      <NoticesPart work={work} />

      <Part label={t('rr-wk-abstract', { defaultValue: 'Abstract' })} id="abstract">
        {work.abstract ? (
          <AbstractMarks abstract={work.abstract} />
        ) : (
          <Empty>{t('rr-wk-no-abstract', { defaultValue: 'The sources hold no abstract for this paper.' })}</Empty>
        )}
      </Part>

      <Part label={t('pp-wk-part-record', { defaultValue: 'Record' })} id="record" wide>
        <PaperRecord work={work} witnesses={witnesses} member={member} readable={readable} />
      </Part>

      <Part label={t('rr-cite-title', { defaultValue: 'Cite' })} id="cite">
        <CitePanel rec={rec} bare />
      </Part>

      {lists.open ? (
        <>
          <CitationPart work={work} dir="references" query={lists.refs} held={lists.held} onAsk={lists.ask} startRef={lists.ref} />
          <CitationPart work={work} dir="cited-by" query={lists.citing} held={lists.held} onAsk={lists.ask} />
        </>
      ) : null}

      <ByYear work={work} />
      <NeighboursPanel workId={work.id} />

      {savable && kept ? (
        <Part label={t('pp-wk-part-copy', { defaultValue: 'Your copy' })} id="your-copy">
          {saved.signedIn && saved.item ? (
            <ShelfEditor item={saved.item} onChange={saved.put} />
          ) : local ? (
            <>
              <BrowserShelfEditor keep={local} />
              <SignInToKeep />
            </>
          ) : null}
        </Part>
      ) : null}

      <Part label={t('rr-foot-sources', { defaultValue: 'Sources' })} id="sources">
        <SourceCredits used={[work.source]} provenance={work.provenance} arxivId={work.ids.arxiv} />
      </Part>
    </SheetBody>
  );
}

export default function WorkPage() {
  const { t } = useTranslation(NS);
  const address = usePaperAddress();
  const q = useQuery(workQueryOptions(address));
  const kind = t('pp-wk-kind', { defaultValue: 'Paper' });
  if (q.isPending) {
    return (
      <SheetBody>
        <SheetRecord kind={kind} title={t('pp-wk-opening', { defaultValue: 'Opening the paper' })} />
        <div className="pp-wk-state">
          <Loading lines={4} />
        </div>
      </SheetBody>
    );
  }
  if (q.isError) {
    const missing = q.error instanceof HttpError && q.error.status === 404;
    const down = q.error instanceof HttpError && q.error.status === 503;
    return (
      <SheetBody>
        <SheetRecord kind={kind} title={missing ? t('rr-status-missing-title', { defaultValue: 'Nothing at this address.' }) : t('rr-status-error-title', { defaultValue: 'This page did not load.' })} />
        <div className="pp-wk-state">
          {missing ? (
            <Empty act={<Act to="/rmh-research/search">{t('rr-nav-search', { defaultValue: 'Search' })}</Act>}>
              {t('rr-wk-missing', { defaultValue: 'No index knows this paper.' })}
            </Empty>
          ) : (
            <Failed onRetry={() => void q.refetch()}>
              {down
                ? t('rr-wk-source-down', { defaultValue: 'The indexes did not answer. Try again in a minute.' })
                : t('rr-source-error', { defaultValue: 'The index did not answer. It is usually back within a minute.' })}
            </Failed>
          )}
        </div>
      </SheetBody>
    );
  }
  return <WorkBody work={q.data.work} />;
}
