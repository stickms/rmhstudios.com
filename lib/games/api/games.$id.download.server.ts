import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { games } from '@/lib/catalog';
import { orFallback } from '@/lib/errors/settle';
import { SYSTEMS, systemOf } from '@/lib/games/downloads';
import { newestDownload, releasePage } from '@/lib/games/downloads.server';

const query = z.object({ system: z.enum(SYSTEMS).optional().catch(undefined) });

function to(location: string): Response {
  return new Response(null, {
    status: 302,
    // It depends on the browser that asks, and on what is newest.
    headers: { Location: location, 'Cache-Control': 'private, no-store', 'X-Robots-Tag': 'noindex' },
  });
}

/**
 * GET /api/games/$id/download?system=windows|mac|linux: the newest version of a game to download, as the file itself.
 * Without `system` it is the one the browser says it runs on. A phone has none and is led to the game's page.
 */
export const route = apiRoute('/api/games/$id/download', {
  GET: defineHandler({ auth: 'none', rateLimit: 'read', query }, async ({ request, params, query }) => {
    const game = games.find((g) => g.id === params.id && g.downloads);
    if (!game) return new Response('Not found', { status: 404 });
    const system = query.system ?? systemOf(request.headers.get('user-agent') ?? '');
    if (!system || !game.downloads?.includes(system)) return to(game.href);
    const file = await orFallback(newestDownload(game.id, system), releasePage(game.id), {
      source: 'api:game-download',
    });
    return to(file ?? game.href);
  }),
});
