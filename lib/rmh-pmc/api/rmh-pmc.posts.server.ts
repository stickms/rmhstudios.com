import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { pmcPostsApi } from '@/lib/rmh-pmc/posts.contract';
import { listPmcPosts } from '@/lib/rmh-pmc/posts.server';

/** GET /api/rmh-pmc/posts — the newsroom's live posts, newest first. Public. */
export const route = apiRoute('/api/rmh-pmc/posts', {
  GET: implement(
    pmcPostsApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: z.object({ limit: z.coerce.number().int().min(1).max(50).optional() }),
    },
    async ({ query }) => ({ posts: await listPmcPosts(query.limit) }),
  ),
});
