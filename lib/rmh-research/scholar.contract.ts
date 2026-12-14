/**
 * Contracts of the research co-scientist's data API. Client-safe: types only. The schemas are in
 * `scholar/schemas.ts`, the handlers in `api/research.*.server.ts`, the sources in `scholar/` (OpenAlex, Crossref,
 * PubMed, Europe PMC, arXiv and DataCite, all keyless; `scholar/sources.ts` lists them).
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type {
  citationsQuery,
  factsQuery,
  fieldQuery,
  idQuery,
  registerQuery,
  researcherWorksQuery,
  searchQuery,
  startRIndexBody,
  suggestQuery,
} from './scholar/schemas';
import type { countQuery, doiQuery } from './scholar/schemas';
import type { NoticesResponse } from './scholar/notices';
import type {
  FieldRef,
  ListMode,
  RegisterPage,
  Researcher,
  ResearcherFacts,
  RIndexState,
  SearchResult,
  SourcesState,
  Work,
  WorkSummary,
} from './scholar/types';

/** What a search found, and where to go straight away when the query was an identifier that resolved. */
export type SearchResponse = SearchResult & {
  resolved: { kind: 'work' | 'author'; id: string } | null;
};

/**
 * An OpenAlex list. `mode: 'top'` means the full list could not be fetched (the credit gate is closed and no copy is
 * kept): `results` are the ten most cited, and `until` is when the full list is back.
 */
export interface WorkListResponse {
  total: number;
  page: number;
  perPage: number;
  results: WorkSummary[];
  mode: ListMode;
  until: string | null;
}

export interface FieldFeedResponse {
  field: FieldRef & { slug: string; domain: number };
  /** The window the feed covers: papers published on or after this ISO date. */
  since: string;
  total: number;
  results: WorkSummary[];
  topTopics: { name: string; count: number }[];
  /** 'top': the ten most cited only, no topics, until `until`. */
  mode: ListMode;
  until: string | null;
}

export interface PulseResponse {
  since: string;
  total: number;
  /** The most cited papers published in the window, across every field. */
  results: WorkSummary[];
  /** Papers published in the window, per field. */
  fields: { id: number; count: number }[];
  /** 'top': the pulse could not be fetched and has no top form; it is empty and the page hides the figure. */
  mode: ListMode;
  until: string | null;
}

export interface Suggestion {
  kind: 'work' | 'author';
  id: string;
  label: string;
  hint: string | null;
}

export const searchApi = endpoint<{
  query: z.infer<typeof searchQuery>;
  res: SearchResponse;
}>()({ method: 'GET', path: '/api/research/search' });

/** One paper, by any address. 404 when no index knows it. */
export const workApi = endpoint<{
  query: z.infer<typeof idQuery>;
  res: { work: Work };
}>()({ method: 'GET', path: '/api/research/work' });

export const workCitationsApi = endpoint<{
  query: z.infer<typeof citationsQuery>;
  res: WorkListResponse;
}>()({ method: 'GET', path: '/api/research/work/citations' });

/** One researcher, by OpenAlex id or ORCID. 404 when OpenAlex does not know them. */
export const researcherApi = endpoint<{
  query: z.infer<typeof idQuery>;
  res: { researcher: Researcher };
}>()({ method: 'GET', path: '/api/research/researcher' });

export const researcherWorksApi = endpoint<{
  query: z.infer<typeof researcherWorksQuery>;
  res: WorkListResponse;
}>()({ method: 'GET', path: '/api/research/researcher/works' });

/** A researcher's stored r-index, finished, in progress or waiting; `null` before anyone asked for it. */
export const rIndexApi = endpoint<{
  query: z.infer<typeof idQuery>;
  res: { state: RIndexState | null };
}>()({ method: 'GET', path: '/api/research/r-index' });

/**
 * Start measuring a researcher's r-index, or join the run already going. 202 when the run waits for the OpenAlex
 * daily reset (`state.waitingUntil`); 429 when the site's daily starts are used.
 */
export const startRIndexApi = endpoint<{
  body: z.infer<typeof startRIndexBody>;
  res: { state: RIndexState; started: boolean };
}>()({ method: 'POST', path: '/api/research/r-index' });

export const fieldFeedApi = endpoint<{
  query: z.infer<typeof fieldQuery>;
  res: FieldFeedResponse;
}>()({ method: 'GET', path: '/api/research/field' });

export const pulseApi = endpoint<{
  res: PulseResponse;
}>()({ method: 'GET', path: '/api/research/pulse' });

/** Wikidata and ROR facts about a researcher. `facts` is null when OpenAlex does not know them. 503 when Wikidata fails. */
export const researcherFactsApi = endpoint<{
  query: z.infer<typeof factsQuery>;
  res: { facts: ResearcherFacts | null };
}>()({ method: 'GET', path: '/api/research/researcher/facts' });

/** Each source's state and the OpenAlex credit level. */
export const sourcesApi = endpoint<{
  res: SourcesState;
}>()({ method: 'GET', path: '/api/research/sources' });

export const registerApi = endpoint<{
  query: z.infer<typeof registerQuery>;
  res: RegisterPage;
}>()({ method: 'GET', path: '/api/research/register' });

export const suggestApi = endpoint<{
  query: z.infer<typeof suggestQuery>;
  res: { suggestions: Suggestion[] };
}>()({ method: 'GET', path: '/api/research/suggest' });

/**
 * A paper's time: how many works citing it, and how many works it cites, per publication year (two
 * `group_by=publication_year` calls, one credit each, kept 24 hours). `mode: 'uncounted'` when the credit gate
 * refused both or the record has no OpenAlex id: the page draws the uncounted stub and `until` says when to ask again.
 */
export interface WorkTimeResponse {
  mode: 'full' | 'uncounted';
  citing: { year: number; count: number }[];
  references: { year: number; count: number }[];
  /** ISO time OpenAlex was read for these counts. */
  readAt: string | null;
  until: string | null;
}

export const workTimeApi = endpoint<{
  query: z.infer<typeof idQuery>;
  res: WorkTimeResponse;
}>()({ method: 'GET', path: '/api/research/work/time' });

/**
 * The notices Crossref holds on a DOI (retractions, expressions of concern, corrections; Retraction Watch's records
 * arrive through Crossref). Public and cached an hour. 400 for a malformed DOI, 503 when Crossref did not answer
 * (never cached, so it is never read as "no notice").
 */
export const workNoticesApi = endpoint<{
  query: z.infer<typeof doiQuery>;
  res: NoticesResponse;
}>()({ method: 'GET', path: '/api/research/work/notices' });

/**
 * How many works fall under some conditions, for the composer's live counts. `basis` says what was counted:
 * 'titles' (OpenAlex's free title match, so the words count works whose title matches), 'filters' (a field, years,
 * open access or a type, counted by OpenAlex for one credit) or 'pubmed' (PubMed's own count). `count` is null when
 * it is not counted: `reason` 'budget' (the credit gate is closed) or 'source' (the source cannot count that
 * condition). The page draws a null count as the uncounted stub and never as a length.
 */
export interface CountResponse {
  count: number | null;
  /** ISO time the source was read. */
  readAt: string;
  basis: 'titles' | 'filters' | 'pubmed';
  reason?: 'budget' | 'source';
}

export const countApi = endpoint<{
  query: z.infer<typeof countQuery>;
  res: CountResponse;
}>()({ method: 'GET', path: '/api/research/count' });
