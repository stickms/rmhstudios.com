import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockBuildsApi } from '@features/deadlock/engine/deadlock.contract';
import { BUILD_LANGUAGES, BUILD_SORTS } from '@features/deadlock/engine/meta';
import { getBuilds } from '@features/deadlock/engine/meta.server';
import { upstream } from '@features/deadlock/engine/respond.server';

const query = z.object({
  hero: z.coerce.number().int().min(1).max(100_000).optional(),
  sort: z.enum(BUILD_SORTS).optional(),
  lang: z.enum([...BUILD_LANGUAGES, 'any']).optional(),
  q: z.string().trim().max(60).optional(),
  start: z.coerce.number().int().min(0).max(1_200).optional(),
});

/** GET /api/deadlock/builds: a page of the game's community builds, by hero, sort and name. */
export const route = apiRoute('/api/deadlock/builds', {
  GET: implement(
    deadlockBuildsApi,
    { auth: 'none', rateLimit: { limit: 40, windowMs: 60_000, prefix: 'deadlock-builds' }, query },
    async ({ query: q }) => {
      const page = await upstream(() =>
        getBuilds({
          heroId: q.hero ?? null,
          sort: q.sort ?? 'weekly',
          lang: !q.lang || q.lang === 'any' ? null : q.lang,
          search: q.q ?? '',
          start: q.start ?? 0,
        }),
      );
      if (page instanceof Response) return page;
      return Response.json(page, { headers: { 'Cache-Control': 'public, max-age=300' } });
    },
  ),
});
