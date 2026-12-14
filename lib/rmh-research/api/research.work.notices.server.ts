import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { workNoticesApi } from '@/lib/rmh-research/scholar.contract';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { workNotices } from '@/lib/rmh-research/scholar/notices.server';
import { doiQuery } from '@/lib/rmh-research/scholar/schemas';
import { sourceUnavailable } from './source-errors.server';

/**
 * GET /api/research/work/notices?doi=: the retraction, concern and correction notices Crossref holds on a DOI, with
 * Retraction Watch's records among them. One Crossref single-record read on a cold cache (no OpenAlex credit), kept
 * 24 hours on the server and an hour at the edge. Crossref failing answers 503, uncached.
 */
export const route = apiRoute('/api/research/work/notices', {
  GET: implement(
    workNoticesApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: doiQuery,
      cache: { visibility: 'public', maxAge: 3600, sMaxAge: 3600, staleWhileRevalidate: 3600 },
    },
    async ({ query }) => {
      try {
        return await workNotices(query.doi);
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
