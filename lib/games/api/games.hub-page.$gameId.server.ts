import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getHubPageApi } from '@/lib/games/community-pages.contract';
import { getHub } from '@/lib/games/hub.server';

/** GET /api/games/hub-page/$gameId — what `/games/hub/$gameId`'s loader reads, for the same viewer. */
export const route = apiRoute('/api/games/hub-page/$gameId', {
  GET: implement(getHubPageApi, { auth: 'optional', rateLimit: 'read' }, async ({ request, params, session }) => {
    const user = session?.user as { id: string; isAdmin?: boolean } | undefined;
    const n = Number(new URL(request.url).searchParams.get('page'));
    const page = Number.isInteger(n) && n > 1 && n < 10_000 ? n : 1;
    const hub = await getHub({ id: user?.id ?? null, isAdmin: !!user?.isAdmin }, params.gameId ?? '', page);
    if (!hub) return Response.json({ error: 'NOT_FOUND' }, { status: 404 });
    return Response.json(hub, {
      headers: { 'Cache-Control': 'private, no-store' },
    });
  }),
});
