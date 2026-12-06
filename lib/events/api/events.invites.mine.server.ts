import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { declineQuery } from '@/lib/events/invites-schema';
import { declineInviteApi, myInvitesApi } from '@/lib/events/invites.contract';
import { decline, listMyInvites } from '@/lib/events/invites.server';

/**
 * GET    /api/events/invites/mine            — the viewer's pending invites (events they were asked to and have not answered).
 * DELETE /api/events/invites/mine?eventId=…  — decline one: the invite is deleted and the event leaves their calendar.
 */
export const route = apiRoute('/api/events/invites/mine', {
  GET: implement(myInvitesApi, { rateLimit: 'read' }, async ({ userId }) => ({
    invites: await listMyInvites(userId),
  })),

  DELETE: implement(declineInviteApi, { rateLimit: 'write', query: declineQuery }, async ({ userId, query }) => {
    await decline(query.eventId, userId);
    return { success: true as const };
  }),
});
