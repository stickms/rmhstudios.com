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
  researcherWorksApi,
  rIndexApi,
  searchApi,
  suggestApi,
  workApi,
  workCitationsApi,
} from './scholar.contract';
import type { ResearchSearch } from './params';

const LONG = 5 * 60_000;

export const searchQueryOptions = (s: ResearchSearch & { q: string }) =>
  contractQuery(
    ['rr', 'search', s.q, s.kind ?? 'works', s.source ?? 'openalex', s.page ?? 1, s.from ?? 0, s.to ?? 0, s.oa ?? '', s.sort ?? 'relevance', s.field ?? 0],
    searchApi,
    {
      query: {
        q: s.q,
        ...(s.kind ? { kind: s.kind } : {}),
        ...(s.source ? { source: s.source } : {}),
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

export const suggestQueryOptions = (q: string) =>
  contractQuery(['rr', 'suggest', q], suggestApi, { query: { q }, retries: 0 }, { staleTime: LONG, enabled: q.trim().length >= 2 });
