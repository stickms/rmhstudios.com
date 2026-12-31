import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getThreadPageApi } from '@/lib/games/community-pages.contract';
import { getThreadPage } from '@/lib/games/hub.server';

/** GET /api/games/thread-page/$gameId/$threadId — what the discussion page's loader reads, for the same viewer. */
export const route = apiRoute('/api/games/thread-page/$gameId/$threadId', {
  GET: implement(getThreadPageApi, { auth: 'optional', rateLimit: 'read' }, async ({ params, session }) => {
    const user = session?.user as { id: string; isAdmin?: boolean } | undefined;
    const viewer = { id: user?.id ?? null, isAdmin: !!user?.isAdmin };
    const page = await getThreadPage(viewer, params.gameId ?? '', params.threadId ?? '');
    if (!page) return Response.json({ error: 'NOT_FOUND' }, { status: 404 });
    return Response.json(page, {
      headers: { 'Cache-Control': 'private, no-store' },
    });
  }),
});
