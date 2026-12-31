/** GET /api/feed/thread/$rootId: the thread's posts the caller may see, oldest first. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getThread } from '@/lib/feed/thread.server';
import { getThreadApi } from '@/lib/feed/thread.contract';

export const route = apiRoute('/api/feed/thread/$rootId', {
  GET: implement(getThreadApi, { auth: 'optional' }, async ({ params, userId }) => {
    const items = await getThread(params.rootId, userId ?? null);
    if (!items) return Response.json({ error: 'Not found' }, { status: 404 });
    return { items };
  }),
});
