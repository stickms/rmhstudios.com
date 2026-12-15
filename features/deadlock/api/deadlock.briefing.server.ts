import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { invalidateTag } from '@/lib/cached.server';
import { refusalBody } from '@/lib/errors/codes';
import { isAITextConfigured } from '@/lib/ai/text.server';
import { deadlockBriefingApi } from '@features/deadlock/engine/deadlock.contract';
import { recentBriefings, writeBriefing } from '@features/deadlock/engine/briefing.server';
import { dayKey } from '@features/deadlock/engine/stats';
import { trackerTimeZone } from '@features/deadlock/engine/store.server';
import { DEADLOCK_CACHE_TAG } from '@features/deadlock/engine/sync.server';

/** POST /api/deadlock/briefing: an admin rewrites today's briefing now (the worker otherwise does it after a sync). */
export const route = apiRoute('/api/deadlock/briefing', {
  POST: implement(
    deadlockBriefingApi,
    { auth: 'admin', rateLimit: { limit: 6, windowMs: 10 * 60_000, prefix: 'deadlock-briefing' } },
    async () => {
      if (!isAITextConfigured()) return Response.json(refusalBody('AI_UNAVAILABLE'), { status: 503 });
      const day = dayKey(Math.floor(Date.now() / 1000), trackerTimeZone());
      await writeBriefing(day);
      await invalidateTag(DEADLOCK_CACHE_TAG);
      const latest = (await recentBriefings(1))[0] ?? null;
      return { ok: true as const, briefing: latest };
    },
  ),
});
