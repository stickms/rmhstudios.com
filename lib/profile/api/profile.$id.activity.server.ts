import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/profile/profile-extras.contract';
import { getProfileActivity } from '@/lib/profile/activity.server';

/**
 * GET /api/profile/:id/activity — posts per UTC day over the last 26 weeks, for
 * the profile heatmap (lib/profile/activity.server.ts, which the profile route
 * loader also calls to send the grid with the page).
 */
export const route = apiRoute('/api/profile/$id/activity', {
  GET: implement(
    C.getProfileActivityApi,
    { auth: 'optional', rateLimit: 'read', label: 'profile-activity' },
    async ({ params, userId: viewerId }) => {
      const activity = await getProfileActivity(params.id, viewerId);
      return Response.json(activity, { headers: { 'Cache-Control': 'private, max-age=60' } });
    },
  ),
});
