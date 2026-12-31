import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getProfilePageApi } from '@/lib/games/community-pages.contract';
import { getSteamProfile } from '@/lib/games/profile.server';

/** GET /api/games/profile-page/$id — what `/games/profile/$id`'s loader reads: the same privacy checks, same viewer. */
export const route = apiRoute('/api/games/profile-page/$id', {
  GET: implement(getProfilePageApi, { auth: 'optional', rateLimit: 'read' }, async ({ params, session }) => {
    const profile = await getSteamProfile(session?.user.id ?? null, params.id ?? '');
    if (!profile) return Response.json({ error: 'NOT_FOUND' }, { status: 404 });
    return Response.json({ profile, signedIn: !!session }, { headers: { 'Cache-Control': 'private, no-store' } });
  }),
});
