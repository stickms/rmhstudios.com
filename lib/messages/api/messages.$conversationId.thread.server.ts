import { refusalBody } from '@/lib/errors/codes';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { messageThreadApi } from '@/lib/messages/message-actions.contract';
import { threadQuery } from '@/lib/messages/message-actions-schema';
import { loadThreadPage, threadPeer } from '@/lib/messages/mutations.server';

/**
 * GET /api/messages/$conversationId/thread — the viewer-scoped message page.
 *
 * A separate route from the older `GET /api/messages/$conversationId`, which
 * predates H1 and returned raw columns: it had no notion of a tombstone, so it
 * handed a participant the text of a message that was unsent, and no notion
 * of `DirectMessageHide`, so "delete for me" would undo itself on the next
 * reload. Redaction and hiding live on the read path
 * (`lib/messages/message-view.ts`), and this is the read path the client uses.
 *
 * The old route now serves this same page (through `loadThreadPage`) for any
 * consumer still on it, so neither path can return an unsent message's text.
 */

export const route = apiRoute('/api/messages/$conversationId/thread', {
  GET: implement(
    messageThreadApi,
    { rateLimit: 'read', query: threadQuery },
    async ({ params, userId, query }) => {
      const page = await loadThreadPage({
        conversationId: params.conversationId,
        userId,
        cursor: query.cursor ?? null,
        limit: query.limit,
      });
      if (!page) return Response.json({ ...refusalBody('CONVERSATION_NOT_FOUND') }, { status: 404 });
      return { ...page, other: await threadPeer(params.conversationId, userId) };
    },
  ),
});
