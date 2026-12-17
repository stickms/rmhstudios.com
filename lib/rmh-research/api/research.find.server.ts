import { apiRoute } from '@/lib/api/route.server';
import { buildCacheHeaders } from '@/lib/api/handler.server';
import { implement } from '@/lib/api/implement.server';
import { rateLimitAddress } from '@/lib/api/ip-allowlist';
import { orFallback } from '@/lib/errors/settle';
import { getClientIp } from '@/lib/rate-limit.server';
import { findApi } from '@/lib/rmh-research/find.contract';
import { find } from '@/lib/rmh-research/scholar/find/service.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { measuredR } from '@/lib/rmh-research/scholar/r-index-store.server';
import { findQuery } from '@/lib/rmh-research/scholar/schemas';
import type { ResearcherSummary } from '@/lib/rmh-research/scholar/types';
import { sourceUnavailable } from './source-errors.server';

/** As many as a search (`research.search.server.ts`): the answer holds one, and its passes are requests too. */
const FIND_LIMIT = { policy: 'read', limit: 30, windowMs: 60_000, prefix: 'research-find' } as const;

/** What `/api/research/search` declares, for an answer that is the same for every reader. */
const SHARED = buildCacheHeaders({ visibility: 'public', maxAge: 30, sMaxAge: 60, staleWhileRevalidate: 120 });
const NOT_SHARED = { 'Cache-Control': 'private, no-store' };

/**
 * GET /api/research/find: the search that works out what the words are first (`scholar/find/service.server.ts`).
 *
 * The language model behind it has its own, tighter limit, counted in `scholar/find/model.server.ts` only when a
 * call is really made: six a minute for one address, exact. A reader over it still gets an answer, from the rules.
 * That answer and one made while the model was failing are theirs alone (`private, no-store`); every other answer is
 * the same for everyone and is cached like a search. No `cache` is declared on the wrapper because the policy
 * depends on the answer, which also keeps the wrapper's URL-keyed micro-cache from handing one reader's degraded
 * answer to the next.
 */
export const route = apiRoute('/api/research/find', {
  GET: implement(
    findApi,
    { auth: 'none', rateLimit: FIND_LIMIT, query: findQuery },
    async ({ query, request }) => {
      try {
        const { body, shared } = await find(query, { address: rateLimitAddress(getClientIp(request)) });
        // A researcher the site has measured shows their r-index on the row, as in a search. Never part of a kept answer.
        const rows: ResearcherSummary[] = [...body.people, ...(body.search.kind === 'authors' ? body.search.results : [])];
        const r = rows.length ? await orFallback(measuredR(rows.map((p) => p.id)), new Map<string, number>(), { source: 'rmh-research:find-r' }) : new Map<string, number>();
        const withR = <T extends ResearcherSummary>(p: T): T => (r.has(p.id) ? { ...p, r: r.get(p.id) ?? null } : p);
        const out = {
          ...body,
          people: body.people.map(withR),
          search: body.search.kind === 'authors' ? { ...body.search, results: body.search.results.map(withR) } : body.search,
        };
        return Response.json(out, { headers: shared ? SHARED : NOT_SHARED });
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
