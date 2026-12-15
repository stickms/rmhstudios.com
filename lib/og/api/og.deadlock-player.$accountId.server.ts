import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { OG_RATE_LIMIT } from '@/lib/og/rate-limit.server';
import { renderDeadlockPlayerCard } from '@/lib/og/deadlock-card.server';
import { staticCardImageFor } from '@/lib/og/static-card-index';
import { getPlayerReport } from '@features/deadlock/engine/read.server';
import { accountParam } from '@features/deadlock/engine/respond.server';

/**
 * GET /api/og/deadlock-player/$accountId: the Open Graph card for a player's RMH Deadlock page, in the tracker's own
 * design (`lib/og/deadlock-card.server.tsx`).
 *
 * Reads the same report the page shows (`getPlayerReport`: stored for a stack member, read live and cached ten minutes
 * for anyone else) and draws its all-time matchmade figures, rank, form and most played hero. An id that is not an
 * account, or an account the upstream does not know, is a 404, as on the page. When the upstream cannot be reached the
 * answer is a short-lived redirect to the stack card: an unfurl with the tracker's card is better than none.
 */
export const route = apiRoute('/api/og/deadlock-player/$accountId', {
  GET: defineHandler({ auth: 'none', rateLimit: OG_RATE_LIMIT }, async ({ params }) => {
    const accountId = accountParam(params.accountId);
    if (!accountId) return new Response('Not found', { status: 404 });
    try {
      const report = await getPlayerReport(accountId);
      if (!report) return new Response('Not found', { status: 404 });
      const png = await renderDeadlockPlayerCard(report);
      return new Response(new Uint8Array(png), {
        headers: {
          'Content-Type': 'image/png',
          'Cache-Control': 'public, max-age=900, s-maxage=1800, stale-while-revalidate=86400',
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
