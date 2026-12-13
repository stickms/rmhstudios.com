/**
 * The data model of RMH Research's live index: real papers and researchers,
 * read from OpenAlex (every field), PubMed (biomedicine) and Crossref (DOI
 * metadata), cached by the server and shaped here for the pages.
 *
 * Client-safe plain types. Nothing here is fiction: titles, names and numbers
 * come from the sources and are shown as the source gave them, with the source
 * named beside them. Ids are the sources' own (`W…` and `A…` for OpenAlex).
 */

/** The four domains OpenAlex files every field under. */
export type DomainId = 1 | 2 | 3 | 4;

/** An OpenAlex field: one of 26, ids 11 to 36 (`fields.ts` holds the table). */
export interface FieldRef {
  id: number;
  name: string;
}

export interface TopicRef {
  id: string;
  name: string;
  field: FieldRef | null;
  subfield: string | null;
}

export interface AuthorRef {
  /** OpenAlex author id (`A…`), or null for a byline the source could not resolve. */
  id: string | null;
  name: string;
  orcid: string | null;
  institutions: string[];
}

/** Where a copy of the paper can be read. */
export interface Locations {
  /** The best free PDF at its host, to link to. Not every one may be copied: see `readable`. */
  pdfUrl: string | null;
  /** The publisher's or repository's landing page. */
  landingUrl: string | null;
  isOpenAccess: boolean;
  /** OpenAlex's open-access status: gold, green, hybrid, bronze, diamond, closed. */
  oaStatus: string | null;
  /**
   * True when a free copy is under a licence that lets the site keep and serve it, so the paper opens in the site's
   * reader (`REDISTRIBUTABLE_LICENCES` in `openalex.server.ts`). Otherwise the reader links to the copy at its host.
   */
  readable: boolean;
}

export interface WorkIds {
  openalex: string | null;
  doi: string | null;
  pmid: string | null;
  pmcid: string | null;
  arxiv: string | null;
}

/** One row in a result list. */
export interface WorkSummary {
  /** The id the site addresses the paper by: OpenAlex `W…` when known, else `pmid:…`. */
  id: string;
  title: string;
  year: number | null;
  /** ISO date, when the source gives one. */
  date: string | null;
  type: string | null;
  venue: string | null;
  authors: AuthorRef[];
  /** True when the byline was cut to its first authors. */
  moreAuthors: boolean;
  citedBy: number;
  field: FieldRef | null;
  ids: WorkIds;
  locations: Locations;
  /** Which index the row came from. */
  source: 'openalex' | 'pubmed';
}

export interface YearCount {
  year: number;
  count: number;
}

export interface Biblio {
  volume: string | null;
  issue: string | null;
  firstPage: string | null;
  lastPage: string | null;
}

/** A paper's own page. */
export interface Work extends WorkSummary {
  abstract: string | null;
  topics: TopicRef[];
  keywords: string[];
  biblio: Biblio;
  publisher: string | null;
  /** Citations received per year, oldest first. */
  citesByYear: YearCount[];
  referenceCount: number;
  /** OpenAlex ids of papers OpenAlex judges related. */
  related: string[];
  language: string | null;
  retracted: boolean;
}

export interface InstitutionRef {
  id: string | null;
  name: string;
  country: string | null;
}

/** A row in a researcher list. */
export interface ResearcherSummary {
  id: string;
  name: string;
  orcid: string | null;
  institution: InstitutionRef | null;
  works: number;
  citations: number;
  h: number | null;
  /** The researcher's most frequent topics' fields, most frequent first. */
  fields: FieldRef[];
  topTopics: string[];
}

export interface Researcher extends ResearcherSummary {
  i10: number | null;
  meanCitedness2y: number | null;
  institutions: InstitutionRef[];
  worksByYear: YearCount[];
  citesByYear: YearCount[];
  topics: { name: string; count: number; field: FieldRef | null }[];
  alternateNames: string[];
}

export type SearchKind = 'works' | 'authors';
export type SearchSource = 'openalex' | 'pubmed';
export type WorkSort = 'relevance' | 'cited' | 'newest';

export interface WorkSearchResult {
  kind: 'works';
  source: SearchSource;
  total: number;
  page: number;
  perPage: number;
  results: WorkSummary[];
  /** Matching papers per publication year, for the year ruler. Empty when the source cannot count them. */
  years: YearCount[];
}

export interface AuthorSearchResult {
  kind: 'authors';
  source: 'openalex';
  total: number;
  page: number;
  perPage: number;
  results: ResearcherSummary[];
  years: YearCount[];
}

export type SearchResult = WorkSearchResult | AuthorSearchResult;

/** What a reader typed, once its shape is recognised (`ids.ts`). */
export type QueryIntent =
  | { kind: 'doi'; value: string }
  | { kind: 'pmid'; value: string }
  | { kind: 'pmcid'; value: string }
  | { kind: 'arxiv'; value: string }
  | { kind: 'openalex-work'; value: string }
  | { kind: 'openalex-author'; value: string }
  | { kind: 'orcid'; value: string }
  | { kind: 'text'; value: string };

// ── the r-index of a real researcher ─────────────────────────────────────

/** One paper's resonance, as computed from OpenAlex (`r-index.server.ts`). */
export interface PaperResonance {
  id: string;
  title: string;
  year: number | null;
  field: FieldRef | null;
  /** Every citation OpenAlex counts. */
  raw: number;
  /** Citations from papers that share no author with this one and were themselves cited, or are recent. */
  live: number;
  /** Live citations from another field. */
  carried: number;
  /** `live + carried`: the number the r-index cuts on. */
  score: number;
}

export type RIndexStatus = 'queued' | 'running' | 'done' | 'failed';

export interface RIndexState {
  authorId: string;
  status: RIndexStatus;
  /** Papers measured so far, and the papers that could still change the answer. */
  progress: { done: number; total: number };
  /** The r-index so far: a floor while running, the answer when done. */
  r: number;
  h: number | null;
  /** Papers in the r core (score at least r), highest score first. Present once done. */
  core: PaperResonance[];
  /** Totals over every measured paper. */
  totals: { raw: number; live: number; carried: number; score: number };
  /** Live citations by citing field, over the measured papers: where the work travelled. */
  reach: { field: FieldRef; count: number }[];
  computedAt: string | null;
  error: string | null;
}

/** A researcher in the r-index register (every researcher the site has measured). */
export interface RegisterEntry {
  id: string;
  name: string;
  institution: string | null;
  r: number;
  h: number | null;
  works: number;
  citations: number;
  field: FieldRef | null;
  computedAt: string;
}

export interface RegisterPage {
  total: number;
  page: number;
  perPage: number;
  entries: RegisterEntry[];
}
