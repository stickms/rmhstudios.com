/** POST /api/harbours/$id/voyages: a ship sails to a friend, with what is wanted for its cargo. */
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { answered, harbourCaller } from '@/lib/harbours/caller.server';
import { sendVoyageApi } from '@/lib/harbours/harbours.contract';
import { sendVoyage } from '@/lib/harbours/harbours.server';
import { sendVoyageBody } from '@/lib/harbours/schema';

export const route = apiRoute('/api/harbours/$id/voyages', {
  POST: implement(
    sendVoyageApi,
    {
      ...harbourCaller,
      rateLimit: {
        policy: 'write',
        scope: 'user',
        prefix: 'harbour-send',
        limit: 20,
      },
      body: sendVoyageBody,
    },
    ({ userId, params, body }) => answered(userId, (me) => sendVoyage(me, params.id ?? '', body)),
  ),
});
