import { apiRoute } from '@/lib/api/route.server';
import { z } from 'zod';
import { implement } from '@/lib/api/implement.server';
import { getQotdThreadApi } from '@/lib/posts-plus/qotd.contract';
import { getThread } from '@/lib/posts-plus/qotd.server';
import { dayKeySchema } from '@/lib/posts-plus/schema';
import { utcDayKey } from '@/lib/posts-plus/constants';

/**
 * GET /api/qotd/thread?day=YYYY-MM-DD - one day's question as a post (X4): the post to read and answer, and its
 * reply count. No `day` means today. Only today and the archive window resolve; the post is made on first read.
 */
export const route = apiRoute('/api/qotd/thread', {
  GET: implement(
    getQotdThreadApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: z.object({ day: dayKeySchema.optional() }),
    },
    async ({ query }) => {
      const thread = await getThread(query.day ?? utcDayKey());
      if (!thread) return Response.json({ error: 'Not found' }, { status: 404 });
      return Response.json(thread, { headers: { 'Cache-Control': 'public, max-age=30, stale-while-revalidate=30' } });
    },
  ),
});
