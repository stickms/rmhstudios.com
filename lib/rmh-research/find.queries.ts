/**
 * React Query options for the understood search (`GET /api/research/find`), beside `scholar.queries.ts`. On the
 * server `contractQuery` runs the handler in-process, so the search route's loader seeds the page.
 */
import { contractQuery } from '@/lib/route/route-query';
import { findApi } from './find.contract';
import type { ResearchSearch } from './params';

const LONG = 5 * 60_000;

/**
 * An understood search, one pass of it. Every filter of the address is in the key, and the pass is the key's last
 * element, as in `searchQueryOptions`, so `sameSearch` tells two passes of one search from two searches. No retry: when
 * this fails the page asks the plain search instead.
 */
export const findQueryOptions = (s: ResearchSearch & { q: string }, pass = 0) =>
  contractQuery(
    [
      'rr',
      'find',
      s.q,
      s.kind ?? 'works',
      s.source ?? 'all',
      s.type ?? 'any',
      s.page ?? 1,
      s.from ?? 0,
      s.to ?? 0,
      s.oa ?? '',
      s.sort ?? '',
      s.field ?? 0,
      s.institution ?? '',
      s.author ?? '',
      s.venue ?? '',
      s.drop ?? '',
      s.interpret ?? '',
      pass,
    ],
    findApi,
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
        ...(s.oa ? { oa: '1' as const } : {}),
        ...(s.sort ? { sort: s.sort } : {}),
        ...(s.field ? { field: s.field } : {}),
        ...(s.institution ? { institution: s.institution } : {}),
        ...(s.author ? { author: s.author } : {}),
        ...(s.venue ? { venue: s.venue } : {}),
        ...(s.drop ? { drop: s.drop } : {}),
        ...(s.interpret ? { interpret: s.interpret } : {}),
      },
      retries: 0,
    },
    { staleTime: LONG, retry: false },
  );
