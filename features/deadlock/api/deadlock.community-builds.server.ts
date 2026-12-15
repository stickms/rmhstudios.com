import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockCommunityBuildsApi } from '@features/deadlock/engine/deadlock.contract';
import { listCommunityBuilds } from '@features/deadlock/engine/builds.server';

const query = z.object({
  hero: z.coerce.number().int().min(1).max(100_000).optional(),
  sort: z.enum(['top', 'new']).optional(),
  q: z.string().trim().max(60).optional(),
  author: z.string().trim().min(1).max(40).optional(),
  start: z.coerce.number().int().min(0).max(2_400).optional(),
});

/** GET /api/deadlock/community-builds: members' public builds, by hero, most saved or newest, by words or an item. */
export const route = apiRoute('/api/deadlock/community-builds', {
  GET: implement(
    deadlockCommunityBuildsApi,
    { auth: 'optional', rateLimit: 'read', query },
    async ({ query: q, userId }) => {
      const page = await listCommunityBuilds({
        userId,
        heroId: q.hero ?? null,
        sort: q.sort ?? 'top',
        q: q.q || null,
        authorId: q.author ?? null,
        start: q.start ?? 0,
      });
      // Who is hidden depends on the reader, so nothing shared caches it.
      return Response.json(page, { headers: { 'Cache-Control': 'private, max-age=30' } });
    },
  ),
});
