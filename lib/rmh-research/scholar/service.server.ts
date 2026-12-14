/**
 * What the research API answers, composed from the sources. The endpoints in `../api/` are thin; the decisions (which
 * index, what to fall back to, what to keep) are here and in `search/`.
 *
 * - A search by identifier opens that record (`resolved`). Words go to the joined list (`search/joined.server.ts`), to
 *   the one index the reader picked (`search/single.server.ts`), or to researcher search (`search/people.server.ts`).
 * - A paper's record (`fullWork`) comes from OpenAlex when it knows the paper, else from the index the address names:
 *   Crossref or DataCite for a DOI, arXiv for an arXiv id, PubMed for a PMID. Records are kept stale-while-revalidate,
 *   so a source that fails or a closed credit gate serves the last good copy.
 */
import { cachedMiss, cachedSWR } from '@/lib/cached.server';
import { arxivById } from './clients/arxiv.server';
import { crossrefWork } from './clients/crossref.server';
import { dataciteWork } from './clients/datacite.server';
import { ocCitationCount } from './clients/opencitations.server';
import { authorAddressFor, parseQuery, workAddressFor } from './ids';
import { budgetLevel } from './net/budget.server';
import { SourceError } from './net/http.server';
import { fetchWork, getResearcher } from './openalex.server';
import { pubmedAbstract, pubmedRecord } from './pubmed.server';
import { candidateToRow, keyValue, rowAddress, type Candidate } from './search/candidate';
import { searchJoined } from './search/joined.server';
import { findResearchers } from './search/people.server';
import { searchOne } from './search/single.server';
import type { IndexId, SearchSource, TypeFilter, WorkSource } from './sources';
import type { Provenance, SearchKind, Work, WorkSort, WorkSummary, WorkVersion } from './types';
import type { SearchResponse } from '../scholar.contract';

export interface SearchInput {
  q: string;
  kind?: SearchKind | undefined;
  /** Absent means the joined list ('all'). */
  source?: SearchSource | undefined;
  /** Absent means any type. */
  type?: Exclude<TypeFilter, 'any'> | undefined;
  pass?: number | undefined;
  page?: number | undefined;
  from?: number | undefined;
  to?: number | undefined;
  oa?: '1' | undefined;
  sort?: WorkSort | undefined;
  field?: number | undefined;
}

export const PER_PAGE = 20;

/** A work page's record cut back to a list row. */
function summaryOf(work: Work): WorkSummary {
  return {
    id: work.id,
    title: work.title,
    year: work.year,
    date: work.date,
    type: work.type,
    venue: work.venue,
    authors: work.authors.slice(0, 8),
    moreAuthors: work.moreAuthors || work.authors.length > 8,
    citedBy: work.citedBy,
    field: work.field,
    ids: work.ids,
    locations: work.locations,
    source: work.source,
    ...(work.kind ? { kind: work.kind } : {}),
    retracted: work.retracted,
    ...(work.citedBySource ? { citedBySource: work.citedBySource } : {}),
  };
}

/**
 * Search. An identifier (DOI, PMID, PMCID, arXiv id, OpenAlex id, ORCID) is looked up directly and named in
 * `resolved`, so the page can open it; anything else is a full-text search.
 */
export async function search(input: SearchInput): Promise<SearchResponse> {
  const page = input.page ?? 1;
  const intent = parseQuery(input.q);
  if (intent.kind !== 'text') {
    const authorAddress = authorAddressFor(intent);
    if (authorAddress) {
      const researcher = await getResearcher(authorAddress);
      return {
        kind: 'authors',
        source: 'openalex',
        total: researcher ? 1 : 0,
        exactTotal: true,
        page: 1,
        perPage: PER_PAGE,
        hasMore: false,
        results: researcher ? [researcher] : [],
        years: [],
        notices: [],
        until: null,
        resolved: researcher ? { kind: 'author', id: researcher.id } : null,
      };
    }
    const workAddress = workAddressFor(intent);
    if (workAddress) {
      const [work, budget] = await Promise.all([fullWork(workAddress), budgetLevel()]);
      return {
        kind: 'works',
        source: input.source ?? 'all',
        total: work ? 1 : 0,
        exactTotal: true,
        page: 1,
        perPage: PER_PAGE,
        hasMore: false,
        results: work ? [summaryOf(work)] : [],
        years: work?.year ? [{ year: work.year, count: 1 }] : [],
        yearsScope: 'results',
        sortApplied: input.sort ?? 'relevance',
        typeApplied: input.type ?? 'any',
        sources: [],
        pending: [],
        pass: input.pass ?? 0,
        notices: [],
        level: budget.level,
        until: null,
        resolved: work ? { kind: 'work', id: work.id } : null,
      };
    }
  }
  const q = intent.value;
  if (input.kind === 'authors') {
    const res = await findResearchers({ q, page, field: input.field ?? null });
    return { ...res, resolved: null };
  }
  const one = {
    q,
    page,
    sort: input.sort ?? 'relevance',
    type: input.type ?? 'any',
    field: input.field ?? null,
    from: input.from ?? null,
    to: input.to ?? null,
    oa: input.oa === '1',
    pass: input.pass ?? 0,
  } as const;
  const source = input.source ?? 'all';
  const res = source === 'all' ? await searchJoined(one) : await searchOne(source, one);
  return { ...res, resolved: null };
}

// ── records ───────────────────────────────────────────────────────────────

const DAY = 86_400_000;
const OC_BOX_MS = 2_000;
/**
 * How long a cold record waits for PubMed's or arXiv's abstract, in all: arXiv's queue alone can take seconds, and the
 * page's first byte waits on this. An abstract that lands later is in its own cache, and `fullWork` picks it up on the
 * next view within `ABSTRACT_PEEK_MS`.
 */
const ABSTRACT_BOX_MS = 4_000;
const ABSTRACT_PEEK_MS = 1_500;

/** A confirmed "no index knows this paper": not stored under the record key, only under the short negative key. */
class WorkNotFound extends Error {
  constructor() {
    super('work not found');
    this.name = 'WorkNotFound';
  }
}

const EMPTY_BIBLIO = { volume: null, issue: null, firstPage: null, lastPage: null } as const;

function boxed<T>(p: Promise<T>, ms: number, fallback: T): Promise<T> {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve(fallback), ms);
    p.then(
      (v) => {
        clearTimeout(timer);
        resolve(v);
      },
      () => {
        clearTimeout(timer);
        resolve(fallback);
      },
    );
  });
}

/** A lookup that may fail: a `SourceError` is kept for later and counts as "not found here". */
async function attempt<T>(run: () => Promise<T | null>, errors: SourceError[]): Promise<T | null> {
  try {
    return await run();
  } catch (err) {
    if (!(err instanceof SourceError)) throw err;
    errors.push(err);
    return null;
  }
}

/** The other versions a candidate names (Crossref's preprint relations, arXiv's journal DOI, DataCite's concept). */
function versionsOfCandidate(c: Candidate): WorkVersion[] {
  const kind: WorkVersion['kind'] = c.source === 'datacite' ? 'version' : c.kind === 'preprint' ? 'published' : 'preprint';
  const source: WorkSource = c.source === 'openalex-titles' ? 'openalex' : c.source;
  return c.links.slice(0, 8).flatMap((link) => {
    const m = /^(doi|arxiv|pmid):(.+)$/.exec(link);
    if (!m?.[1] || !m[2]) return [];
    const doi = m[1] === 'doi' ? m[2] : null;
    const url = doi ? `https://doi.org/${doi}` : m[1] === 'arxiv' ? `https://arxiv.org/abs/${m[2]}` : null;
    return [{ id: /[\s<>"]/.test(link) || link.length > 200 ? '' : link, kind, source, venue: null, year: null, doi, url }];
  });
}

/** A record built from one index's candidate, with OpenCitations' count when it is the larger. */
async function workFromCandidate(c: Candidate): Promise<Work> {
  const row = candidateToRow(c);
  const source: IndexId = row.source;
  // Crossref's abstracts are publishers' text under their own terms: never shown.
  const abstract = c.source === 'crossref' ? null : c.abstract;
  const doi = keyValue(c, 'doi');
  const oc = doi ? await boxed(ocCitationCount(doi), OC_BOX_MS, null) : null;
  const own = c.citedBy;
  const ocWins = oc != null && oc > (own ?? -1);
  const citedBy = ocWins ? oc : (own ?? 0);
  const provenance: Provenance = {
    record: source,
    abstract: abstract ? source : null,
    citedBy: ocWins ? 'opencitations' : own != null ? source : null,
  };
  // The row names its index as the count's source; OpenCitations replaces it when its count is the larger.
  const { citedBySource: _rowCountSource, ...base } = row;
  return {
    ...base,
    id: row.id || rowAddress(c),
    citedBy,
    ...(ocWins ? { citedBySource: 'opencitations' as const } : own != null ? { citedBySource: source } : {}),
    abstract,
    topics: [],
    keywords: [],
    biblio: { ...EMPTY_BIBLIO },
    publisher: c.publisher,
    citesByYear: [],
    referenceCount: 0,
    related: [],
    language: null,
    retracted: c.retracted,
    versions: versionsOfCandidate(c),
    provenance,
  };
}

/** PubMed's abstract for the record, else arXiv's. Both are cached on their own, absences included. */
async function otherAbstract(work: Work): Promise<{ abstract: string; from: WorkSource } | null> {
  if (work.ids.pmid) {
    const abstract = await attempt(() => pubmedAbstract(work.ids.pmid!), []);
    if (abstract) return { abstract, from: 'pubmed' };
  }
  if (work.ids.arxiv) {
    const c = await attempt(() => arxivById(work.ids.arxiv!), []);
    if (c?.abstract) return { abstract: c.abstract, from: 'arxiv' };
  }
  return null;
}

/** An OpenAlex record, with PubMed's or arXiv's abstract when OpenAlex has none, waiting for it at most `boxMs`. */
async function withAbstract(work: Work, boxMs: number): Promise<Work> {
  if (work.abstract) return { ...work, provenance: { record: 'openalex', abstract: 'openalex', citedBy: 'openalex' } };
  const found = await boxed(otherAbstract(work), boxMs, null);
  return { ...work, abstract: found?.abstract ?? null, provenance: { record: 'openalex', abstract: found?.from ?? null, citedBy: 'openalex' } };
}

/** A kept OpenAlex record that has no abstract yet, but PubMed or arXiv may have one by now. */
function mayGainAbstract(work: Work | null): work is Work {
  return !!work && !work.abstract && work.provenance?.record === 'openalex' && !!(work.ids.pmid || work.ids.arxiv);
}

/** Load one record through the chain for its address. Throws `WorkNotFound` only when every index said no. */
async function loadWork(address: string): Promise<Work> {
  const errors: SourceError[] = [];
  const fromOpenAlex = await attempt(() => fetchWork(address), errors);
  if (fromOpenAlex) return withAbstract(fromOpenAlex, ABSTRACT_BOX_MS);

  const m = /^(doi|pmid|pmcid|arxiv):(.+)$/i.exec(address);
  const kind = m?.[1]?.toLowerCase();
  const value = m?.[2]?.trim() ?? '';
  let found: Work | null = null;
  if (kind === 'doi') {
    const c = (await attempt(() => crossrefWork(value.toLowerCase()), errors)) ?? (await attempt(() => dataciteWork(value.toLowerCase()), errors));
    if (c) found = await workFromCandidate(c);
  } else if (kind === 'arxiv') {
    const c = await attempt(() => arxivById(value), errors);
    if (c) found = await workFromCandidate(c);
  } else if (kind === 'pmid' && /^\d{1,9}$/.test(value)) {
    const [row, abstract] = await Promise.all([attempt(() => pubmedRecord(value), errors), attempt(() => pubmedAbstract(value), [])]);
    if (row) {
      found = {
        ...row,
        abstract,
        topics: [],
        keywords: [],
        biblio: { ...EMPTY_BIBLIO },
        publisher: null,
        citesByYear: [],
        referenceCount: 0,
        related: [],
        language: null,
        retracted: row.retracted ?? false,
        provenance: { record: 'pubmed', abstract: abstract ? 'pubmed' : null, citedBy: null },
      };
    }
  }
  if (found) return found;
  // An index that failed may know the paper: that is not "not found", and a stale copy (if any) keeps serving.
  if (errors.length) throw errors[errors.length - 1];
  throw new WorkNotFound();
}

/** A work address in the one form the caches key on: `W…` upper case, the rest lower case (DOIs are case-blind). */
function addressKey(address: string): string {
  return address.trim().toLowerCase();
}

/**
 * One paper with everything the work page shows. Fresh for 24 hours and kept 13 days more while a refresh runs; a
 * confirmed "no index knows it" is remembered for an hour. A source failure with no copy throws `SourceError` (503).
 */
export function fullWork(address: string): Promise<Work | null> {
  const a = address.trim();
  if (!/^W\d{2,12}$/i.test(a) && !/^(doi|pmid|pmcid|arxiv):\S+$/i.test(a)) return Promise.resolve(null);
  const normal = /^W/i.test(a) ? a.toUpperCase() : a;
  const key = addressKey(a);
  return cachedMiss(
    `rr:work:404:${key}`,
    async () => {
      try {
        return await cachedSWR(`rr:work:v3:${key}`, { ttlMs: DAY, swrMs: 13 * DAY }, () => loadWork(normal));
      } catch (err) {
        if (err instanceof WorkNotFound) return null;
        throw err;
      }
    },
    { negativeTtlMs: 3_600_000 },
  ).then((work) => (mayGainAbstract(work) ? withAbstract(work, ABSTRACT_PEEK_MS) : work));
}

/** The first day of the month `months` before `now`, as an ISO date: a window that changes once a month, so it caches. */
export function windowStart(now: Date, months: number): string {
  const d = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - months, 1));
  return d.toISOString().slice(0, 10);
}
