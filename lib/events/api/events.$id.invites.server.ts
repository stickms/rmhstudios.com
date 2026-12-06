import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { MAX_EVENT_INVITES } from '@/lib/events/invites';
import { inviteBody, uninviteQuery } from '@/lib/events/invites-schema';
import { inviteApi, listInvitesApi, uninviteApi } from '@/lib/events/invites.contract';
import { invite, listInvites, uninvite, type InviteResult } from '@/lib/events/invites.server';
import { refusalBody } from '@/lib/errors/codes';

function refused(result: Extract<InviteResult<unknown>, { ok: false }>): Response {
  return Response.json(refusalBody(result.code, result.params), { status: result.status });
}

/**
 * GET    /api/events/$id/invites            — the people invited (the host or an accepted co-host).
 * POST   /api/events/$id/invites            — invite a member `{ userId }` (at most 50 per event; a repeat is a no-op).
 * DELETE /api/events/$id/invites?userId=…   — take an invite back.
 */
export const route = apiRoute('/api/events/$id/invites', {
  GET: implement(listInvitesApi, { rateLimit: 'read' }, async ({ params, userId }) => {
    const result = await listInvites(params.id, userId);
    return result.ok ? { invites: result.value, max: MAX_EVENT_INVITES } : refused(result);
  }),

  POST: implement(inviteApi, { rateLimit: 'write', body: inviteBody }, async ({ params, userId, body }) => {
    const result = await invite({ eventId: params.id, actorId: userId, inviteeId: body.userId });
    return result.ok ? result.value : refused(result);
  }),

  DELETE: implement(uninviteApi, { rateLimit: 'write', query: uninviteQuery }, async ({ params, userId, query }) => {
    const result = await uninvite({ eventId: params.id, actorId: userId, inviteeId: query.userId });
    return result.ok ? { success: true as const } : refused(result);
  }),
});
