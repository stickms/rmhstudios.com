import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { translateCommentApi } from '@/lib/ai/ai.contract';
import { prisma } from '@/lib/prisma.server';
import { isAITextConfigured } from '@/lib/ai/text.server';
import { TRANSLATE_LANGS, TRANSLATE_RATE_LIMIT, translateShared } from '@/lib/ai/translate.server';
import { canReadThread } from '@/lib/feed/audience.server';

/** GET /api/comments/$commentId/translate?to=<lang> — AI translation of a comment. */
export const route = apiRoute('/api/comments/$commentId/translate', {
  // No `cache` declaration, on purpose. This used to be public for 1h in the
  // browser and 24h in shared caches, with the "is the comment still there"
  // check only on an in-process memo miss. A comment removed by its author or
  // a moderator therefore kept being served - translated, from the CDN - for up
  // to a day, and nothing can recall a shared-cache copy. Moderation state is
  // never allowed to be stale (03-rules 1.3), so there is no TTL that justifies
  // it. The expensive part is the AI round trip, and that stays memoized below;
  // what is checked fresh on EVERY request is the one indexed row that decides
  // whether the answer may be shown at all.
  GET: implement(translateCommentApi, { auth: 'optional', rateLimit: TRANSLATE_RATE_LIMIT }, async ({ request, params, userId }) => {
    if (!isAITextConfigured())
      return Response.json({ error: 'Translation unavailable' }, { status: 503 });

    const to = new URL(request.url).searchParams.get('to') || 'English';
    if (!TRANSLATE_LANGS.has(to))
      return Response.json({ error: 'Unsupported language' }, { status: 400 });

    // Fresh on every request: the comment must exist, be undeleted, and sit on a
    // post this viewer may see. (Previously only checked on a memo miss.)
    const comment = await prisma.rMHarkComment.findUnique({
      where: { id: params.commentId },
      select: {
        content: true,
        deletedAt: true,
        rmhark: { select: { userId: true, audience: true, deletedAt: true, communityId: true } },
      },
    });
    if (!comment || comment.deletedAt || !comment.rmhark)
      return Response.json({ error: 'Comment not found' }, { status: 404 });
    if (!(await canReadThread(comment.rmhark, userId)))
      return Response.json({ error: 'Comment not found' }, { status: 404 });

    // Only reached after the per-viewer check above, so it cannot serve restricted text. Shared across processes and
    // keyed by the text itself, so an edit is a new entry and identical text is paid for once (lib/ai/translate.server).
    const outcome = await translateShared(comment.content, to, userId);
    if (outcome.kind === 'busy') {
      return Response.json(
        { error: 'Too many requests' },
        { status: 429, headers: { 'Retry-After': String(outcome.retryAfter) } },
      );
    }
    return Response.json({ text: outcome.text, language: to, ...(outcome.cached ? { cached: true } : {}) });
  }),
});
