import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { vibeVersionsApi } from '@/lib/rmhvibe/vibe-page.contract';
import { listVibeVersions } from '@/lib/rmhvibe/vibe.server';

/** GET /api/vibe/view/:slug/versions */
export const route = apiRoute('/api/vibe/view/$slug/versions', {
  GET: implement(vibeVersionsApi, { auth: 'none', rateLimit: 'read', microCache: false }, async ({ params }) => ({
    versions: await listVibeVersions(params.slug),
  })),
});
