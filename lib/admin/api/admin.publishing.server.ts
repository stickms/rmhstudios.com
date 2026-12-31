import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getAdminPublishingApi } from '@/lib/admin/admin-tools.contract';
import { BUSINESSES } from '@/lib/businesses';
import { games } from '@/lib/catalog';

/** GET /api/admin/publishing: the choices of the publishing pages drawn by Rust. */
export const route = apiRoute('/api/admin/publishing', {
  GET: implement(getAdminPublishingApi, { auth: 'admin', rateLimit: 'read' }, () => ({
    games: games.map((g): [string, string] => [g.id, g.title]),
    businesses: BUSINESSES.map((b): [string, string] => [b.id, b.name]),
  })),
});
