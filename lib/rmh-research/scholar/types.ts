/**
 * The data model of RMH Research's live index: real papers and researchers,
 * read from OpenAlex (every field), PubMed (biomedicine) and Crossref (DOI
 * metadata), cached by the server and shaped here for the pages.
 *
 * Client-safe plain types. Nothing here is fiction: titles, names and numbers
 * come from the sources and are shown as the source gave them, with the source
 * named beside them. Ids are the sources' own (`W…` and `A…` for OpenAlex).
 */
import type { BudgetLevel, IndexId, SearchSource, SourceId, TypeFilter, WorkKind, WorkSource } from './sources';

export type { BudgetLevel, IndexId, SearchSource, SourceId, TypeFilter, WorkKind, WorkSource } from './sources';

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

/** One index that returned a row in the joined list, and the row's place in that index's own list. */
export interface FoundIn {
  source: IndexId;
  /** 1-based within that index's list. */
  rank: number;
}

/** Another version of a paper merged into its row: the preprint of a published article, or the reverse. */
export interface WorkVersion {
  /** The site address of this version when it has one (`W…`, `doi:…`, `arxiv:…`, `pmid:…`), else ''. */
  id: string;
  kind: 'preprint' | 'published' | 'version';
  source: WorkSource;
  venue: string | null;
  year: number | null;
  doi: string | null;
  url: string | null;
}

/**
 * One copy of a paper as OpenAlex lists it: where it is, which version, under what licence. Record data: the licence
 * is OpenAlex's reading, shown as given. `reusable` is true only for the licences the site may store and serve
 * (`REDISTRIBUTABLE_LICENCES`), which is also when the site's reader opens it.
 */
export interface Copy {
  host: string | null;
  version: 'submitted' | 'accepted' | 'published' | null;
  /** OpenAlex's licence id (`cc-by`, `other-oa`, `publisher-specific-oa`, `public-domain`…), or null for none stated. */
  licence: string | null;
  landingUrl: string | null;
  pdfUrl: string | null;
  free: boolean;
  reusable: boolean;
}

/** Which index gave a record, its abstract and its citation count. */
export interface Provenance {
  record: WorkSource;
  abstract: WorkSource | null;
  citedBy: WorkSource | 'opencitations' | null;
}

/** One row in a result list. */
export interface WorkSummary {
  /**
   * The id the site addresses the paper by: `W…` when OpenAlex knows it, else `doi:…`, `pmid:…`, `arxiv:…`, or ''
   * when no address is safe (then the row links to its landing page).
   */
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
  /** Which index the row's metadata came from. */
  source: WorkSource;
  kind?: WorkKind;
  retracted?: boolean;
  /** Joined search only: the indexes that returned it, with their ranks. */
  found?: FoundIn[];
  /** Other versions merged into this row (preprint and published). */
  versions?: WorkVersion[];
  /** Who gave `citedBy` when it is not OpenAlex. */
  citedBySource?: WorkSource | 'opencitations';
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
  versions?: WorkVersion[];
  /** Every copy OpenAlex lists (at most 12, one per landing page). Absent on records from other indexes. */
  copies?: Copy[];
  provenance?: Provenance;
}

export interface InstitutionRef {
  id: string | null;
  name: string;
  country: string | null;
  /** ROR id (`https://ror.org/…` cut to the bare id), when OpenAlex gives one. */
  ror?: string | null;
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
  /** The r-index, when the site has measured them (set on a search answer, never stored with the row). */
  r?: number | null;
}

export interface Researcher extends ResearcherSummary {
  i10: number | null;
  meanCitedness2y: number | null;
  institutions: InstitutionRef[];
  worksByYear: YearCount[];
  citesByYear: YearCount[];
  topics: { name: string; count: number; field: FieldRef | null; subfield?: string | null }[];
  alternateNames: string[];
  /** Every institution OpenAlex records for them, with the years, most recent first (at most 30). */
  affiliations?: { institution: InstitutionRef; years: number[] }[];
  /** True when the researcher has claimed their profile at OpenAlex. */
  claimed?: boolean;
}

export type SearchKind = 'works' | 'authors';
export type WorkSort = 'relevance' | 'cited' | 'newest';

export type SourceRunState = 'ok' | 'empty' | 'pending' | 'skipped' | 'error' | 'timeout';

/** What one index did for a search. */
export interface SourceRun {
  source: IndexId;
  state: SourceRunState;
  /** Why a source was skipped: its pacing was full, it is resting after failures, or the credit gate is closed. */
  skip?: 'busy' | 'cooling' | 'allowance';
  /** The index's own count for this query, when it gives one. Crossref's counts rows sharing any word. */
  total: number | null;
  reason: 'always' | 'field' | 'type' | 'results' | 'chosen';
}

/**
 * 'openalex-resting': enrichment is limited (the OpenAlex enrich lane is closed). 'openalex-search-resting': the
 * reader picked OpenAlex, its search lane is closed, and the joined list answered. 'depth-limit': the joined list
 * stops after 4 batches. 'people-top-only': researcher search beyond the autocomplete top 10 is resting.
 * 'query-not-understood': the index the reader picked refused the query's syntax (an unbalanced bracket, a field it
 * does not know).
 */
export type SearchNotice = 'openalex-resting' | 'openalex-search-resting' | 'depth-limit' | 'people-top-only' | 'query-not-understood';

export interface WorkSearchResult {
  kind: 'works';
  /** 'all' for the joined list. */
  source: SearchSource;
  total: number;
  /** False for the joined list (rows gathered so far) and for Crossref alone (any-word count). */
  exactTotal: boolean;
  page: number;
  perPage: number;
  hasMore: boolean;
  results: WorkSummary[];
  /** Papers per publication year, for the year ruler (`yearsScope` says what was counted). */
  years: YearCount[];
  /** 'index': the index counted the years. 'results': the years of the rows gathered. */
  yearsScope: 'index' | 'results';
  sortApplied: WorkSort;
  typeApplied: TypeFilter;
  sources: SourceRun[];
  /** Sources still answering. The page asks for the next pass while this is not empty. */
  pending: IndexId[];
  pass: number;
  notices: SearchNotice[];
  level: BudgetLevel;
  /** ISO time when the OpenAlex gate reopens, when a notice depends on it. */
  until: string | null;
}

export interface AuthorSearchResult {
  kind: 'authors';
  source: 'openalex';
  total: number;
  exactTotal: boolean;
  page: number;
  perPage: number;
  hasMore: boolean;
  results: ResearcherSummary[];
  years: YearCount[];
  notices: SearchNotice[];
  until: string | null;
}

/** 'top': the free autocomplete top 10 by citations, shown while the full list cannot be fetched. */
export type ListMode = 'full' | 'top';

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
  /** Set while a run waits for the OpenAlex day to reset. ISO time it is due to start. */
  waitingUntil?: string | null;
  errorCode?: RIndexErrorCode | null;
  /** 'r2' is the counts method. Rows without it are measured again on request. */
  metric?: 'r2';
  /** How many core papers the reach figure covers. 0 when reach was not measured. */
  reachFrom?: number;
}

export type RIndexErrorCode = 'allowance' | 'timeout' | 'stopped' | 'source';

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

// ── researcher facts and source status ────────────────────────────────────

/** Facts about a researcher from Wikidata (matched by ORCID or OpenAlex id, never by name) and ROR. */
export interface ResearcherFacts {
  wikidata: WikidataFacts | null;
  institutions: FactsInstitution[];
}

export interface WikidataFacts {
  qid: string;
  /** https://www.wikidata.org/wiki/<qid> */
  url: string;
  /** P101 labels. */
  fieldsOfWork: string[];
  /** P108 labels. */
  employers: string[];
  /** P166, with the P585 year when present. */
  awards: { label: string; year: number | null }[];
  /** P69 labels. */
  educatedAt: string[];
}

export interface FactsInstitution {
  /** Bare ROR id. */
  ror: string;
  /** https://ror.org/<id> */
  url: string;
  name: string;
  country: string | null;
  types: string[];
  website: string | null;
  established: number | null;
}

export interface SourceStatus {
  id: SourceId;
  state: 'ok' | 'resting';
  until: string | null;
  lastOkAt: string | null;
}

export interface SourcesState {
  level: BudgetLevel;
  levelUntil: string | null;
  sources: SourceStatus[];
}
