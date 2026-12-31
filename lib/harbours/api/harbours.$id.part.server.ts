/** POST /api/harbours/$id/part: no ships to that harbour any more, and none from it. */
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { answered, harbourCaller } from '@/lib/harbours/caller.server';
import { partHarbourApi } from '@/lib/harbours/harbours.contract';
import { part } from '@/lib/harbours/harbours.server';
import { partHarbourBody } from '@/lib/harbours/schema';

export const route = apiRoute('/api/harbours/$id/part', {
  POST: implement(
    partHarbourApi,
    {
      ...harbourCaller,
      rateLimit: {
        policy: 'write',
        scope: 'user',
        prefix: 'harbour-friend',
        limit: 10,
      },
      body: partHarbourBody,
    },
    ({ userId, params, body }) => answered(userId, (me) => part(me, params.id ?? '', body.epoch, body.friend)),
  ),
});
