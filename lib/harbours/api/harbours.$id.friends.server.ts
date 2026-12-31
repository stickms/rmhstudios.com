/** POST /api/harbours/$id/friends: ships may go between this harbour and the one with that code. */
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { answered, harbourCaller } from '@/lib/harbours/caller.server';
import { friendHarbourApi } from '@/lib/harbours/harbours.contract';
import { befriend } from '@/lib/harbours/harbours.server';
import { friendHarbourBody } from '@/lib/harbours/schema';

export const route = apiRoute('/api/harbours/$id/friends', {
  POST: implement(
    friendHarbourApi,
    {
      ...harbourCaller,
      rateLimit: {
        policy: 'write',
        scope: 'user',
        prefix: 'harbour-friend',
        limit: 10,
      },
      body: friendHarbourBody,
    },
    ({ userId, params, body }) => answered(userId, (me) => befriend(me, params.id ?? '', body.epoch, body.code)),
  ),
});
