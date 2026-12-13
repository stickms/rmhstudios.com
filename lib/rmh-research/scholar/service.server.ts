/**
 * What the research API answers, composed from the sources: OpenAlex first, PubMed where a paper or a search is
 * biomedical. The endpoints in `../api/` are thin; the decisions (which source, what to fall back to) are here.
 */
import { authorAddressFor, parseQuery, workAddressFor } from './ids';
import { getResearcher, getWork, searchAuthors, searchWorks } from './openalex.server';
import { pubmedAbstract, pubmedRecord, searchPubmed } from './pubmed.server';
import type { SearchKind, SearchSource, Work, WorkSort, WorkSummary } from './types';
import type { SearchResponse } from '../scholar.contract';

export interface SearchInput {
  q: string;
  kind?: SearchKind | undefined;
  source?: SearchSource | undefined;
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
  };
}

/**
 * Search. An identifier (DOI, PMID, PMCID, arXiv id, OpenAlex id, ORCID) is looked up directly and named in
 * `resolved`, so the page can open it; anything else is a full-text search of the chosen index.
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
        page: 1,
        perPage: PER_PAGE,
        results: researcher ? [researcher] : [],
        years: [],
        resolved: researcher ? { kind: 'author', id: researcher.id } : null,
      };
    }
    const workAddress = workAddressFor(intent);
    if (workAddress) {
      const work = await fullWork(workAddress);
      return {
        kind: 'works',
        source: work?.source ?? 'openalex',
        total: work ? 1 : 0,
        page: 1,
        perPage: PER_PAGE,
        results: work ? [summaryOf(work)] : [],
        years: work?.year ? [{ year: work.year, count: 1 }] : [],
        resolved: work ? { kind: 'work', id: work.id } : null,
      };
    }
  }
  const q = intent.value;
  if (input.kind === 'authors') {
    const res = await searchAuthors({ q, page, perPage: PER_PAGE, field: input.field });
    return { ...res, resolved: null };
  }
  if (input.source === 'pubmed') {
    const res = await searchPubmed({
      q,
      page,
      perPage: PER_PAGE,
      from: input.from,
      to: input.to,
      sort: input.sort,
      oa: input.oa === '1',
    });
    return { ...res, resolved: null };
  }
  const res = await searchWorks({
    q,
    page,
    perPage: PER_PAGE,
    from: input.from,
    to: input.to,
    oa: input.oa === '1',
    sort: input.sort,
    field: input.field,
  });
  return { ...res, resolved: null };
}

/**
 * One paper with everything the work page shows. OpenAlex carries most papers; one it lacks an abstract for takes
 * PubMed's, and a PMID that OpenAlex does not know is built from PubMed alone.
 */
export async function fullWork(address: string): Promise<Work | null> {
  const work = await getWork(address);
  if (work) {
    if (!work.abstract && work.ids.pmid) {
      const abstract = await pubmedAbstract(work.ids.pmid);
      if (abstract) return { ...work, abstract };
    }
    return work;
  }
  const pmid = /^pmid:(\d{1,9})$/i.exec(address.trim())?.[1];
  if (!pmid) return null;
  const [row, abstract] = await Promise.all([pubmedRecord(pmid), pubmedAbstract(pmid)]);
  if (!row) return null;
  return {
    ...row,
    abstract,
    topics: [],
    keywords: [],
    biblio: { volume: null, issue: null, firstPage: null, lastPage: null },
    publisher: null,
    citesByYear: [],
    referenceCount: 0,
    related: [],
    language: null,
    retracted: false,
  };
}

/** The first day of the month `months` before `now`, as an ISO date: a window that changes once a month, so it caches. */
export function windowStart(now: Date, months: number): string {
  const d = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - months, 1));
  return d.toISOString().slice(0, 10);
}
