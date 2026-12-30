import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getGroupChatApi } from '@/lib/group-chat/group-chat.contract';
import { db } from '@/lib/db.server';
import { GROUP_KIND, findGroupMembership } from '@/lib/chat/chat.server';
import { userDisplaySelect } from '@/lib/user-display';
import { serializeGroupMembers, serializeGroupMessages } from '@/lib/group-chat/serialize.server';
import { loadGroupPage } from '@/lib/group-chat/page.server';

/** GET /api/group-chats/$id — group detail + messages (members only). */
export const route = apiRoute('/api/group-chats/$id', {
  GET: implement(getGroupChatApi, {}, async ({ request, params, session }) => {
    const userId = session.user.id;

    const membership = await findGroupMembership(params.id, userId, { id: true });
    if (!membership) return Response.json({ error: 'Not found' }, { status: 404 });

    const group = await db.chat.findFirst({
        where: { id: params.id, kind: GROUP_KIND },
      select: {
        id: true,
        name: true,
        ownerId: true,
        members: { select: { role: true, user: { select: userDisplaySelect } } },
      },
    });
    if (!group) return Response.json({ error: 'Not found' }, { status: 404 });

    const query = new URL(request.url).searchParams;
    const page = await loadGroupPage(params.id, {
      before: query.get('before'),
      limit: Number(query.get('limit')),
    });

    // Mark read.
    await db.chatMember.update({
      where: { chatId_userId: { chatId: params.id, userId } },
      data: { lastReadAt: new Date() },
    });

    return Response.json({
      group: {
        id: group.id,
        name: group.name ?? '',
        isOwner: group.ownerId === userId,
        ownerId: group.ownerId,
        members: serializeGroupMembers(group.members),
        messages: await serializeGroupMessages(page.rows, userId),
      },
      hasMore: page.hasMore,
    });
  }),
});
