import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { listAchievements } from '@/lib/achievements.server';

/**
 * GET /api/achievements/mine — the caller's own list, for a page that knows only that they are signed in (the Rust
 * /progress, which names its requests before it knows who is asking).
 */
export const route = apiRoute('/api/achievements/mine', {
  GET: defineHandler({ rateLimit: 'read' }, async ({ userId }) =>
    Response.json(await listAchievements(userId), { headers: { 'Cache-Control': 'private, no-store' } }),
  ),
});
