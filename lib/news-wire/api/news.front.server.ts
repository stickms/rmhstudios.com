import { z } from 'zod';
import { CACHE_POLICY } from '@/lib/api/cache-policies';
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { NEWS_CATEGORIES } from '@/lib/news-wire/categories';
import { loadNewsFront } from '@/lib/news-wire/front.server';
import { getNewsFrontApi } from '@/lib/news-wire/news-wire.contract';

const query = z.object({
  category: z.enum(NEWS_CATEGORIES).optional(),
  q: z.string().trim().max(100).optional(),
  page: z.coerce.number().int().min(1).max(50).optional(),
});

/** GET /api/news/front — one page of the public headlines, for the Rust web server and `/news`. Nobody's own. */
export const route = apiRoute('/api/news/front', {
  GET: implement(
    getNewsFrontApi,
    { auth: 'none', rateLimit: 'read', query, cache: CACHE_POLICY.liveList },
    ({ query }) => loadNewsFront(query),
  ),
});
