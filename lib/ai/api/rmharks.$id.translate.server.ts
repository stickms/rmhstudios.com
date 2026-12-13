import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { translatePostApi } from '@/lib/ai/ai.contract';
import { prisma } from '@/lib/prisma.server';
import { isAITextConfigured } from '@/lib/ai/text.server';
import { TRANSLATE_LANGS, TRANSLATE_RATE_LIMIT, translateShared } from '@/lib/ai/translate.server';
import { canReadThread } from '@/lib/feed/audience.server';
import { isLocked } from '@/lib/feed/map-feed-item.server';
import { isExpired } from '@/lib/posts-plus/constants';

/** GET /api/rmharks/$id/translate?to=English — AI translation of a post. */
export const route = apiRoute('/api/rmharks/$id/translate', {
  GET: implement(translatePostApi, { auth: 'optional', rateLimit: TRANSLATE_RATE_LIMIT }, async ({ request, params, userId }) => {
    if (!isAITextConfigured())
      return Response.json({ error: 'Translation unavailable' }, { status: 503 });

    const to = new URL(request.url).searchParams.get('to') || 'English';
    if (!TRANSLATE_LANGS.has(to))
      return Response.json({ error: 'Unsupported language' }, { status: 400 });

    // Authorize the viewer BEFORE reading (or serving cached) content, mirroring
    // the gates on the canonical post-detail route. Without this, PRIVATE and
    // coins-paywalled posts leaked their substance through the translation.
    // `canReadThread` also refuses a soft-deleted post (author deletion,
    // moderator removal, AutoMod hold: all keep the original text) and a post
    // by an author the viewer blocked or is blocked by; `canViewPost` alone
    // checked neither, so removed content was readable here by anyone with the id.
    const viewerId = userId;
    const post = await prisma.rMHark.findUnique({
      where: { id: params.id },
      select: {
        content: true,
        userId: true,
        audience: true,
        communityId: true,
        deletedAt: true,
        expiresAt: true,
        unlockPrice: true,
        unlocks: { where: { userId: viewerId ?? '' }, select: { id: true } },
      },
    });
    if (!post) return Response.json({ error: 'Post not found' }, { status: 404 });
    // posts-plus X8: a post past its TTL is gone at read time, as on the post route.
    if (isExpired(post.expiresAt)) return Response.json({ error: 'Post not found' }, { status: 404 });
    if (
      !(await canReadThread(
        {
          userId: post.userId,
          audience: post.audience,
          communityId: post.communityId,
          deletedAt: post.deletedAt,
        },
        viewerId,
      ))
    ) {
      return Response.json({ error: 'Post not found' }, { status: 404 });
    }
    if (isLocked(post, viewerId)) {
      return Response.json({ error: 'This post is locked' }, { status: 403 });
    }

    // Only reached after the per-viewer check above, so it cannot serve restricted text. Shared across processes and
    // keyed by the text itself, so an edit is a new entry and identical text is paid for once (lib/ai/translate.server).
    const outcome = await translateShared(post.content, to, userId);
    if (outcome.kind === 'busy') {
      return Response.json(
        { error: 'Too many requests' },
        { status: 429, headers: { 'Retry-After': String(outcome.retryAfter) } },
      );
    }
    return Response.json({ text: outcome.text, language: to, ...(outcome.cached ? { cached: true } : {}) });
  }),
});
