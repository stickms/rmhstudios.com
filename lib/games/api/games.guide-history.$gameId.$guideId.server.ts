import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { games } from '@/lib/catalog';
import { getGuideForHistory } from '@/lib/games/guide-history.server';
import { getGuideHistoryHeadApi } from '@/lib/games/title-page.contract';

/** GET /api/games/guide-history/$gameId/$guideId — the history page's loader, for its author or an admin only. */
export const route = apiRoute('/api/games/guide-history/$gameId/$guideId', {
  GET: implement(getGuideHistoryHeadApi, { rateLimit: 'read' }, async ({ params, session }) => {
    const user = session.user as { id: string; isAdmin?: boolean };
    const gameId = params.gameId ?? '';
    const guide = games.some((g) => g.id === gameId)
      ? await getGuideForHistory({ userId: user.id, isAdmin: !!user.isAdmin }, gameId, params.guideId ?? '')
      : null;
    if (!guide) return Response.json({ error: 'NOT_FOUND' }, { status: 404 });
    return Response.json(guide, {
      headers: { 'Cache-Control': 'private, no-store' },
    });
  }),
});
