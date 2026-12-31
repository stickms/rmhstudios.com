import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getArcadePageApi } from '@/lib/arcade/arcade.contract';
import { getArcadePage } from '@/lib/arcade/page.server';

/** GET /api/arcade/page — what `/arcade` is drawn from, for the viewer or for a visitor. */
export const route = apiRoute('/api/arcade/page', {
  GET: implement(
    getArcadePageApi,
    { auth: 'optional', rateLimit: { limit: 120, windowMs: 60_000, prefix: 'arcade-page' } },
    async ({ session }) => getArcadePage(session?.user.id ?? null),
  ),
});
