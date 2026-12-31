/** POST /api/harbours/$id/landed: what these ships brought is ashore and saved. */
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { answered, harbourCaller } from '@/lib/harbours/caller.server';
import { landedApi } from '@/lib/harbours/harbours.contract';
import { landed } from '@/lib/harbours/harbours.server';
import { landedBody } from '@/lib/harbours/schema';

export const route = apiRoute('/api/harbours/$id/landed', {
  POST: implement(
    landedApi,
    {
      ...harbourCaller,
      rateLimit: {
        policy: 'write',
        scope: 'user',
        prefix: 'harbour-landed',
        limit: 30,
      },
      body: landedBody,
    },
    ({ userId, params, body }) => answered(userId, (me) => landed(me, params.id ?? '', body.epoch, body.ids)),
  ),
});
