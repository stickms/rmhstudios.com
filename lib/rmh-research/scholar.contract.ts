/**
 * Contracts of the research co-scientist's data API. Client-safe: types only. The schemas are in
 * `scholar/schemas.ts`, the handlers in `api/research.*.server.ts`, the sources in `scholar/*.server.ts`
 * (OpenAlex first, PubMed for biomedicine).
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type {
  citationsQuery,
  fieldQuery,
  idQuery,
  registerQuery,
  researcherWorksQuery,
  searchQuery,
  startRIndexBody,
  suggestQuery,
} from './scholar/schemas';
import type {
  FieldRef,
  RegisterPage,
  Researcher,
  RIndexState,
  SearchResult,
  Work,
  WorkSummary,
} from './scholar/types';

/** What a search found, and where to go straight away when the query was an identifier that resolved. */
export type SearchResponse = SearchResult & {
  resolved: { kind: 'work' | 'author'; id: string } | null;
};

export interface WorkListResponse {
  total: number;
  page: number;
  perPage: number;
  results: WorkSummary[];
}

export interface FieldFeedResponse {
  field: FieldRef & { slug: string; domain: number };
  /** The window the feed covers: papers published on or after this ISO date. */
  since: string;
  total: number;
  results: WorkSummary[];
  topTopics: { name: string; count: number }[];
}

export interface PulseResponse {
  since: string;
  total: number;
  /** The most cited papers published in the window, across every field. */
  results: WorkSummary[];
  /** Papers published in the window, per field. */
  fields: { id: number; count: number }[];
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

/** A researcher's stored r-index, finished or in progress; `null` before anyone asked for it. */
export const rIndexApi = endpoint<{
  query: z.infer<typeof idQuery>;
  res: { state: RIndexState | null };
}>()({ method: 'GET', path: '/api/research/r-index' });

/** Start measuring a researcher's r-index, or join the run already going. */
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

export const registerApi = endpoint<{
  query: z.infer<typeof registerQuery>;
  res: RegisterPage;
}>()({ method: 'GET', path: '/api/research/register' });

export const suggestApi = endpoint<{
  query: z.infer<typeof suggestQuery>;
  res: { suggestions: Suggestion[] };
}>()({ method: 'GET', path: '/api/research/suggest' });
