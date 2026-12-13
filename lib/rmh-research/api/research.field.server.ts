import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { fieldFeedApi } from '@/lib/rmh-research/scholar.contract';
import { fieldBySlug } from '@/lib/rmh-research/scholar/fields';
import { fieldFeed } from '@/lib/rmh-research/scholar/openalex.server';
import { fieldQuery } from '@/lib/rmh-research/scholar/schemas';
import { windowStart } from '@/lib/rmh-research/scholar/service.server';

/** GET /api/research/field?slug=: a field's most cited papers of the last twelve months and its busiest topics. */
export const route = apiRoute('/api/research/field', {
  GET: implement(
    fieldFeedApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: fieldQuery,
      cache: { visibility: 'public', maxAge: 1800, sMaxAge: 21600, staleWhileRevalidate: 86400 },
    },
    async ({ query }) => {
      const field = fieldBySlug(query.slug);
      if (!field) return Response.json({ error: 'Not found' }, { status: 404 });
      const feed = await fieldFeed(field.id, windowStart(new Date(), 12));
      return {
        field: { id: field.id, name: field.name, slug: field.slug, domain: field.domain },
        since: feed.since,
        total: feed.total,
        results: feed.results,
        topTopics: feed.topTopics,
      };
    },
  ),
});
