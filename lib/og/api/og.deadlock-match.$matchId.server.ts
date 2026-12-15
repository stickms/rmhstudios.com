import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { OG_RATE_LIMIT } from '@/lib/og/rate-limit.server';
import { renderDeadlockMatchCard } from '@/lib/og/deadlock-card.server';
import { staticCardImageFor } from '@/lib/og/static-card-index';
import { getMatchBoard } from '@features/deadlock/engine/read.server';

/**
 * GET /api/og/deadlock-match/$matchId: the Open Graph card for an RMH Deadlock match page, in the tracker's own design
 * (`lib/og/deadlock-card.server.tsx`): which side won, the mode and length, whether the stack took it, and both sides'
 * six players by souls, as the scoreboard lists them.
 *
 * Reads the board the page shows (`getMatchBoard`, cached a day: a finished match never changes). An id that is not a
 * match id, or a match the upstream does not know, is a 404, as on the page. When the upstream cannot be reached the
 * answer is a short-lived redirect to the stack card.
 */
export const route = apiRoute('/api/og/deadlock-match/$matchId', {
  GET: defineHandler({ auth: 'none', rateLimit: OG_RATE_LIMIT }, async ({ params }) => {
    if (!/^\d{1,12}$/.test(params.matchId)) return new Response('Not found', { status: 404 });
    try {
      const board = await getMatchBoard(Number(params.matchId));
      if (!board) return new Response('Not found', { status: 404 });
      const png = await renderDeadlockMatchCard(board);
      return new Response(new Uint8Array(png), {
        headers: {
          'Content-Type': 'image/png',
          // The match is final; only who is on the stack can change what the card draws.
          'Cache-Control': 'public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800',
        },
      });
    } catch {
      return new Response(null, {
        status: 302,
        headers: { Location: staticCardImageFor('deadlock'), 'Cache-Control': 'public, max-age=300' },
      });
    }
  }),
});
