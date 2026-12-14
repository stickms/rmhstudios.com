/**
 * The open indexes behind RMH Research: who they are, where their terms live, which of them a reader can search,
 * and which sorts and types each one can serve. Client-safe and pure: the pages read the same table the server does.
 *
 * Every source is keyless. Semantic Scholar, the ORCID API, CORE, NASA ADS and Unpaywall are never used, and Google
 * Scholar is never scraped (their terms or their need for an account rule them out).
 */
import type { WorkSort } from './types';

export type SourceId =
  | 'openalex'
  | 'crossref'
  | 'pubmed'
  | 'europepmc'
  | 'arxiv'
  | 'datacite'
  | 'opencitations'
  | 'ror'
  | 'wikidata';
/** Indexes a reader can search. 'pubmed' means NCBI E-utilities. */
export type IndexId = 'openalex' | 'crossref' | 'pubmed' | 'europepmc' | 'arxiv' | 'datacite';
/** 'all' is the joined list. */
export type SearchSource = 'all' | IndexId;
/** Where a row's or record's metadata came from. */
export type WorkSource = IndexId;
export type WorkKind = 'article' | 'preprint' | 'book' | 'dataset' | 'software' | 'other';
export type TypeFilter = 'any' | Exclude<WorkKind, 'other'>;
/** The OpenAlex day as the reader sees it. */
export type BudgetLevel = 'normal' | 'frugal' | 'reserve' | 'resting';

export interface SourceInfo {
  id: SourceId;
  /** Proper noun, shown as is in every language. */
  name: string;
  home: string;
  terms: string;
  licence: 'cc0' | 'nlm' | 'ebi' | 'facts';
  /** 'required': the credit line must be shown wherever its data is. 'named': name it beside its data. */
  credit: 'required' | 'named';
}

export const SOURCES: Record<SourceId, SourceInfo> = {
  openalex: { id: 'openalex', name: 'OpenAlex', home: 'https://openalex.org', terms: 'https://help.openalex.org/access/pricing', licence: 'cc0', credit: 'named' },
  crossref: { id: 'crossref', name: 'Crossref', home: 'https://www.crossref.org', terms: 'https://www.crossref.org/documentation/retrieve-metadata/rest-api/rest-api-metadata-license-information/', licence: 'facts', credit: 'named' },
  pubmed: { id: 'pubmed', name: 'PubMed', home: 'https://pubmed.ncbi.nlm.nih.gov', terms: 'https://www.ncbi.nlm.nih.gov/home/about/policies/', licence: 'nlm', credit: 'required' },
  europepmc: { id: 'europepmc', name: 'Europe PMC', home: 'https://europepmc.org', terms: 'https://www.ebi.ac.uk/about/terms-of-use/', licence: 'ebi', credit: 'required' },
  arxiv: { id: 'arxiv', name: 'arXiv', home: 'https://arxiv.org', terms: 'https://info.arxiv.org/help/api/tou.html', licence: 'cc0', credit: 'required' },
  datacite: { id: 'datacite', name: 'DataCite', home: 'https://datacite.org', terms: 'https://support.datacite.org/docs/datacite-data-file-use-policy', licence: 'cc0', credit: 'named' },
  opencitations: { id: 'opencitations', name: 'OpenCitations', home: 'https://opencitations.net', terms: 'https://opencitations.net/about', licence: 'cc0', credit: 'named' },
  // ROR's FAQ page answered 429 to the shared probe address while this was built, so the terms link is its home page.
  ror: { id: 'ror', name: 'ROR', home: 'https://ror.org', terms: 'https://ror.org/', licence: 'cc0', credit: 'named' },
  wikidata: { id: 'wikidata', name: 'Wikidata', home: 'https://www.wikidata.org', terms: 'https://www.wikidata.org/wiki/Wikidata:Licensing', licence: 'cc0', credit: 'named' },
};

export const SOURCE_IDS = Object.keys(SOURCES) as SourceId[];
export const INDEX_IDS: readonly IndexId[] = ['openalex', 'crossref', 'pubmed', 'europepmc', 'arxiv', 'datacite'];
export const SEARCH_SOURCES: readonly SearchSource[] = ['all', 'openalex', 'crossref', 'pubmed', 'europepmc', 'arxiv', 'datacite'];

export const SORTS_BY_SOURCE: Record<SearchSource, readonly WorkSort[]> = {
  all: ['relevance', 'cited', 'newest'],
  openalex: ['relevance', 'cited', 'newest'],
  crossref: ['relevance', 'cited', 'newest'],
  pubmed: ['relevance', 'newest'],
  europepmc: ['relevance', 'cited', 'newest'],
  arxiv: ['relevance', 'newest'],
  datacite: ['relevance', 'cited', 'newest'],
};

export const TYPES_BY_SOURCE: Record<SearchSource, readonly TypeFilter[]> = {
  all: ['any', 'article', 'preprint', 'book', 'dataset', 'software'],
  openalex: ['any', 'article', 'preprint', 'book', 'dataset'],
  crossref: ['any', 'article', 'preprint', 'book', 'dataset'],
  pubmed: ['any', 'article', 'preprint'],
  europepmc: ['any', 'article', 'preprint'],
  arxiv: ['any'],
  datacite: ['any', 'dataset', 'software'],
};

export const NCBI_DISCLAIMER_URL = 'https://www.ncbi.nlm.nih.gov/home/about/policies/#disclaimer';
export const NCBI_COPYRIGHT_URL = 'https://www.ncbi.nlm.nih.gov/home/about/policies/#copyright';

/** The credit lines a set of sources requires: NCBI's notice for PubMed, arXiv's sentence for arXiv. */
export function requiredCredits(used: readonly SourceId[]): { ncbi: boolean; arxiv: boolean } {
  return { ncbi: used.includes('pubmed'), arxiv: used.includes('arxiv') };
}

/** The abstract page of an arXiv e-print. Rows from arXiv link here and never to a PDF. */
export function arxivAbsUrl(id: string): string {
  return `https://arxiv.org/abs/${id.trim().replace(/v\d+$/i, '')}`;
}

/** Whether a sort is one the source can serve; the search falls back to relevance when it is not. */
export function sortFor(source: SearchSource, sort: WorkSort): WorkSort {
  return SORTS_BY_SOURCE[source].includes(sort) ? sort : 'relevance';
}

/** Whether a type filter is one the source can serve; 'any' when it is not. */
export function typeFor(source: SearchSource, type: TypeFilter): TypeFilter {
  return TYPES_BY_SOURCE[source].includes(type) ? type : 'any';
}
