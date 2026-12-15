import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockHeroApi } from '@features/deadlock/engine/deadlock.contract';
import { getHeroDetail } from '@features/deadlock/engine/meta.server';
import { notFound, upstream } from '@features/deadlock/engine/respond.server';
import { metaQuery } from '@features/deadlock/engine/meta-query';

/** GET /api/deadlock/heroes/$heroId: one hero's figures, matchups, items, ability order, builds and changes. */
export const route = apiRoute('/api/deadlock/heroes/$heroId', {
  GET: implement(
    deadlockHeroApi,
    { auth: 'none', rateLimit: { limit: 40, windowMs: 60_000, prefix: 'deadlock-hero' }, query: metaQuery },
    async ({ params, query: q }) => {
      if (!/^\d{1,6}$/.test(params.heroId ?? '')) return notFound();
      const detail = await upstream(() =>
        getHeroDetail({ rank: q.rank ?? 'all', window: q.window ?? 'patch' }, Number(params.heroId)),
      );
      if (detail instanceof Response) return detail;
      if (!detail) return notFound();
      return Response.json(detail, { headers: { 'Cache-Control': 'public, max-age=600' } });
    },
  ),
});
