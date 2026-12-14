/**
 * React Query options for the research pages, one per contract. On the server, `contractQuery` runs the same
 * handler in-process, so a route loader can seed a page with no second round trip.
 */
import { contractQuery } from '@/lib/route/route-query';
import {
  fieldFeedApi,
  pulseApi,
  registerApi,
  researcherApi,
  researcherFactsApi,
  researcherWorksApi,
  rIndexApi,
  searchApi,
  sourcesApi,
  suggestApi,
  workApi,
  workCitationsApi,
} from './scholar.contract';
import type { ResearchSearch } from './params';

const LONG = 5 * 60_000;

/**
 * A search, one pass of it. `pass` is never in the page URL: the page asks pass + 1 while the answer lists pending
 * sources, and each pass is its own request (and cache entry), so a partial answer never stands in for a later pass.
 */
export const searchQueryOptions = (s: ResearchSearch & { q: string }, pass = 0) =>
  contractQuery(
    [
      'rr',
      'search',
      s.q,
      s.kind ?? 'works',
      s.source ?? 'all',
      s.type ?? 'any',
      s.page ?? 1,
      s.from ?? 0,
      s.to ?? 0,
      s.oa ?? '',
      s.sort ?? 'relevance',
      s.field ?? 0,
      pass,
    ],
    searchApi,
    {
      query: {
        q: s.q,
        ...(s.kind ? { kind: s.kind } : {}),
        ...(s.source ? { source: s.source } : {}),
        ...(s.type ? { type: s.type } : {}),
        ...(pass ? { pass } : {}),
        ...(s.page ? { page: s.page } : {}),
        ...(s.from ? { from: s.from } : {}),
        ...(s.to ? { to: s.to } : {}),
        ...(s.oa ? { oa: s.oa } : {}),
        ...(s.sort ? { sort: s.sort } : {}),
        ...(s.field ? { field: s.field } : {}),
      },
      retries: 1,
    },
    { staleTime: LONG },
  );

export const workQueryOptions = (id: string) =>
  contractQuery(['rr', 'work', id], workApi, { query: { id }, retries: 0 }, { staleTime: LONG });

export const citationsQueryOptions = (id: string, dir: 'cited-by' | 'references', page: number) =>
  contractQuery(['rr', 'cites', id, dir, page], workCitationsApi, { query: { id, dir, page } }, { staleTime: LONG });

export const researcherQueryOptions = (id: string) =>
  contractQuery(['rr', 'researcher', id], researcherApi, { query: { id }, retries: 0 }, { staleTime: LONG });

export const researcherWorksQueryOptions = (id: string, page: number, sort: 'cited' | 'newest') =>
  contractQuery(['rr', 'rworks', id, page, sort], researcherWorksApi, { query: { id, page, sort } }, { staleTime: LONG });

export const rIndexQueryOptions = (id: string) =>
  contractQuery(['rr', 'r-index', id], rIndexApi, { query: { id } }, { staleTime: 0 });

export const fieldFeedQueryOptions = (slug: string) =>
  contractQuery(['rr', 'field', slug], fieldFeedApi, { query: { slug } }, { staleTime: LONG });

export const pulseQueryOptions = () => contractQuery(['rr', 'pulse'], pulseApi, undefined, { staleTime: LONG });

export const registerQueryOptions = (field: number | undefined, page: number) =>
  contractQuery(
    ['rr', 'register', field ?? 0, page],
    registerApi,
    { query: { ...(field ? { field } : {}), page } },
    { staleTime: 30_000 },
  );

/** Each source's state today and the OpenAlex level (Redis only on the server, so cheap to poll). */
export const sourcesQueryOptions = () => contractQuery(['rr', 'sources'], sourcesApi, undefined, { staleTime: 30_000 });

/** Wikidata and ROR facts about a researcher, in the reader's language. */
export const researcherFactsQueryOptions = (id: string, lang: string) =>
  contractQuery(['rr', 'facts', id, lang], researcherFactsApi, { query: { id, lang }, retries: 0 }, { staleTime: 24 * 60 * 60_000 });

export const suggestQueryOptions = (q: string) =>
  contractQuery(['rr', 'suggest', q], suggestApi, { query: { q }, retries: 0 }, { staleTime: LONG, enabled: q.trim().length >= 2 });
