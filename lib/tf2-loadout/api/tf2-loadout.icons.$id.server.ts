/**
 * GET /api/tf2-loadout/icons/:id — one item's inventory icon (`:id` is the defindex; `.webp` optional).
 */

import { apiRoute } from '@/lib/api/route.server';
import { apiError, defineHandler } from '@/lib/api/handler.server';
import { readIcon } from '@/lib/tf2-loadout/icons.server';
import { GAME_ASSET_RATE_LIMIT } from '@/lib/tf2-game/assets/store.server';

export const route = apiRoute('/api/tf2-loadout/icons/$id', {
  GET: defineHandler({ auth: 'none', rateLimit: GAME_ASSET_RATE_LIMIT, etag: false }, async ({ params }) => {
    const m = /^(\d{1,7})(?:\.webp)?$/.exec(params.id);
    if (!m) return apiError('Not found', 404);
    const icon = await readIcon(m[1]);
    if (!icon) return apiError('Not found', 404);
    return new Response(new Uint8Array(icon), {
      headers: {
        'Content-Type': 'image/webp',
        // An icon changes only when the sync re-publishes it.
        'Cache-Control': 'public, max-age=86400, stale-while-revalidate=604800',
        'X-Content-Type-Options': 'nosniff',
      },
    });
  }),
});
