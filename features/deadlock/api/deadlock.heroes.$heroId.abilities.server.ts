import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockAbilitiesApi } from '@features/deadlock/engine/deadlock.contract';
import { getAbilities } from '@features/deadlock/engine/meta.server';
import { notFound, upstream } from '@features/deadlock/engine/respond.server';

/** GET /api/deadlock/heroes/$heroId/abilities: the hero's four abilities, for the build editor and build pages. */
export const route = apiRoute('/api/deadlock/heroes/$heroId/abilities', {
  GET: implement(
    deadlockAbilitiesApi,
    { auth: 'none', rateLimit: { limit: 60, windowMs: 60_000, prefix: 'deadlock-abilities' } },
    async ({ params }) => {
      if (!/^\d{1,6}$/.test(params.heroId ?? '')) return notFound();
      const abilities = await upstream(() => getAbilities(Number(params.heroId)));
      if (abilities instanceof Response) return abilities;
      if (abilities.length === 0) return notFound();
      return Response.json(abilities, { headers: { 'Cache-Control': 'public, max-age=3600' } });
    },
  ),
});
