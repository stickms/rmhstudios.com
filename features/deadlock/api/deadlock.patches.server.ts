import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { orFallback } from '@/lib/errors/settle';
import { deadlockPatchesApi } from '@features/deadlock/engine/deadlock.contract';
import { getPatchNotes } from '@features/deadlock/engine/meta.server';

/** GET /api/deadlock/patches: the game's latest patch notes, from its Steam announcements, as plain blocks. */
export const route = apiRoute('/api/deadlock/patches', {
  GET: implement(
    deadlockPatchesApi,
    { auth: 'none', rateLimit: { limit: 60, windowMs: 60_000, prefix: 'deadlock-meta' } },
    async () => {
      const notes = await orFallback(getPatchNotes(), null, { source: 'deadlock:patches' });
      if (!notes) return Response.json(refusalBody('DEADLOCK_UPSTREAM_UNAVAILABLE'), { status: 503 });
      return Response.json({ notes }, { headers: { 'Cache-Control': 'public, max-age=600' } });
    },
  ),
});
