/** PUT /api/harbours/$id: a garden with a harbour is open. Every half minute, and answers all there is to know. */
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { answered, HarbourRefusal, harbourCaller } from '@/lib/harbours/caller.server';
import { openHarbourApi } from '@/lib/harbours/harbours.contract';
import { openHarbour } from '@/lib/harbours/harbours.server';
import { drawnId, openHarbourBody } from '@/lib/harbours/schema';

export const route = apiRoute('/api/harbours/$id', {
  PUT: implement(
    openHarbourApi,
    {
      ...harbourCaller,
      rateLimit: {
        policy: 'write',
        scope: 'user',
        prefix: 'harbour-open',
        limit: 20,
      },
      body: openHarbourBody,
    },
    ({ userId, params, body }) =>
      answered(userId, (me) => {
        const id = drawnId.safeParse(params.id);
        if (!id.success) throw new HarbourRefusal('bad_input');
        return openHarbour(me, id.data, body);
      }),
  ),
});
