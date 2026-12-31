import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { testDeckApi } from '@/lib/study/tests.contract';
import { getTestDeck } from '@/lib/study.server';

/** GET /api/study/decks/$id/test — the cards of a practice test (owner, editor, or anyone for a public deck). */
export const route = apiRoute('/api/study/decks/$id/test', {
  GET: implement(testDeckApi, { auth: 'optional', rateLimit: 'read' }, async ({ params, session }) => {
    const deck = await getTestDeck(params.id, session?.user?.id ?? null);
    if (!deck) return Response.json({ error: 'Not found' }, { status: 404 });
    return deck;
  }),
});
