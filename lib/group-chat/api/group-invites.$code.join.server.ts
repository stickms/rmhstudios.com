import { refusalBody } from '@/lib/errors/codes';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { joinGroupInviteApi } from '@/lib/group-chat/invites.contract';
import { joinByInvite, previewInviteForRequest } from '@/lib/group-chat/invites.server';
import { defineHandler } from '@/lib/api/handler.server';
import { guardGroupAccount } from '@/lib/messages/send.server';

/**
 * GET  /api/group-invites/$code/join — what the link shows before it is taken up (what the invite page's loader asks).
 *      A link that cannot be used says nothing about any group, and the same rate limit as joining applies.
 * POST /api/group-invites/$code/join — join through a link. Every refusal is the same 400, whatever the cause.
 */
export const route = apiRoute('/api/group-invites/$code/join', {
  GET: defineHandler({ auth: 'optional' }, async ({ request, params, session }) =>
    Response.json(await previewInviteForRequest(request, params.code!, session?.user?.id ?? null)),
  ),
  POST: implement(
    joinGroupInviteApi,
    {
      rateLimit: {
        limit: 20,
        windowMs: 60_000,
        prefix: 'group-invite-join',
      },
    },
    async ({ params, userId }) => {
      const refused = () =>
        Response.json(
          {
            ...refusalBody('GROUP_INVITE_UNUSABLE'),
          },
          {
            status: 400,
          },
        );
      if (await guardGroupAccount(userId)) return refused();
      const result = await joinByInvite(userId, params.code);
      if (!result.ok) return refused();
      return {
        chatId: result.chatId,
      };
    },
  ),
});
