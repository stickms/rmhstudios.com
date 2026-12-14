/** Small builders for candidates and rows in the search tests. */
import type { Candidate } from '../search/candidate';
import type { WorkSummary } from '../types';

export function cand(over: Partial<Candidate> & Pick<Candidate, 'source' | 'keys' | 'title'>): Candidate {
  return {
    rank: 1,
    links: [],
    subtitle: null,
    abstract: null,
    authors: [{ name: 'Ada Lovelace', family: 'Lovelace', orcid: null }],
    moreAuthors: false,
    venue: null,
    year: 2020,
    date: null,
    type: null,
    kind: 'article',
    paratext: false,
    citedBy: null,
    isOpenAccess: false,
    landingUrl: null,
    arxivCategory: null,
    retracted: false,
    publisher: null,
    ...over,
  };
}

export function row(over: Partial<WorkSummary> & Pick<WorkSummary, 'id' | 'title'>): WorkSummary {
  return {
    year: 2020,
    date: null,
    type: 'article',
    venue: null,
    authors: [{ id: 'A1', name: 'Ada Lovelace', orcid: null, institutions: [] }],
    moreAuthors: false,
    citedBy: 0,
    field: null,
    ids: { openalex: over.id, doi: null, pmid: null, pmcid: null, arxiv: null },
    locations: { pdfUrl: null, landingUrl: null, isOpenAccess: false, oaStatus: null, readable: false },
    source: 'openalex',
    kind: 'article',
    ...over,
  };
}
