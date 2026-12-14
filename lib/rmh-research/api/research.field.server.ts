import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { fieldFeedApi } from '@/lib/rmh-research/scholar.contract';
import { fieldFeedSWR } from '@/lib/rmh-research/scholar/lists.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { fieldQuery } from '@/lib/rmh-research/scholar/schemas';
import { sourceUnavailable } from './source-errors.server';

/** GET /api/research/field?slug=: a field's most cited papers of the last twelve months and its busiest topics. */
export const route = apiRoute('/api/research/field', {
  GET: implement(
    fieldFeedApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: fieldQuery,
      cache: { visibility: 'public', maxAge: 600, sMaxAge: 1800, staleWhileRevalidate: 3600 },
    },
    async ({ query }) => {
      try {
        const feed = await fieldFeedSWR(query.slug);
        if (!feed) return Response.json({ error: 'Not found' }, { status: 404 });
        return feed;
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
