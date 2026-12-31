/** POST /api/harbours/$id/answer: agrees to the terms of a ship, names others, or ends it. */
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { answered, harbourCaller } from '@/lib/harbours/caller.server';
import { answerVoyageApi } from '@/lib/harbours/harbours.contract';
import { answerVoyage } from '@/lib/harbours/harbours.server';
import { answerVoyageBody } from '@/lib/harbours/schema';

export const route = apiRoute('/api/harbours/$id/answer', {
  POST: implement(
    answerVoyageApi,
    {
      ...harbourCaller,
      rateLimit: {
        policy: 'write',
        scope: 'user',
        prefix: 'harbour-answer',
        limit: 30,
      },
      body: answerVoyageBody,
    },
    ({ userId, params, body }) => answered(userId, (me) => answerVoyage(me, params.id ?? '', body)),
  ),
});
