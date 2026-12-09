import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { translatePostApi } from '@/lib/ai/ai.contract';
import { prisma } from '@/lib/prisma.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { translateText, isAITextConfigured } from '@/lib/ai/text.server';
import { canReadThread } from '@/lib/feed/audience.server';
import { isLocked } from '@/lib/feed/map-feed-item.server';
import { isExpired } from '@/lib/posts-plus/constants';
import { createHash } from 'node:crypto';

// Translations memoized per (post, language, text). The text hash is in the key
// so an edited post is never served its old translation.
const cache = new Map<string, { text: string; at: number }>();
const TTL_MS = 60 * 60 * 1000;
const MAX_MEMO = 2000;

const ALLOWED_LANGS = new Set([
  'English',
  'Spanish',
  'French',
  'German',
  'Portuguese',
  'Italian',
  'Dutch',
  'Japanese',
  'Korean',
  'Chinese',
  'Russian',
  'Arabic',
  'Hindi',
  'Turkish',
  'Polish',
  'Indonesian',
  'Vietnamese',
  'Urdu',
  'Bengali',
  'Punjabi',
  'Tamil',
  'Telugu',
  'Marathi',
  'Persian',
  'Thai',
  'Ukrainian',
  'Filipino',
  'Malay',
  'Romanian',
  'Greek',
  'Czech',
  'Swedish',
]);

/** GET /api/rmharks/$id/translate?to=English — AI translation of a post. */
export const route = apiRoute('/api/rmharks/$id/translate', {
  GET: implement(translatePostApi, { auth: 'optional' }, async ({ request, params, userId }) => {
    if (!isAITextConfigured())
      return Response.json({ error: 'Translation unavailable' }, { status: 503 });
    const ip = getClientIp(request);
    const { allowed } = rateLimit(ip, { limit: 30, windowMs: 60_000, prefix: 'translate' });
    if (!allowed) return Response.json({ error: 'Too many requests' }, { status: 429 });

    const to = new URL(request.url).searchParams.get('to') || 'English';
    if (!ALLOWED_LANGS.has(to))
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

    // Only reached after the per-viewer authorization above, so it can't serve
    // restricted content.
    const key = `${params.id}:${to}:${createHash('sha1').update(post.content).digest('base64url')}`;
    const cached = cache.get(key);
    if (cached && Date.now() - cached.at < TTL_MS) {
      return Response.json({ text: cached.text, language: to, cached: true });
    }

    const text = await translateText(post.content, to);
    if (text) {
      // Bounded: the memo used to grow for the life of the process.
      if (cache.size >= MAX_MEMO) cache.delete(cache.keys().next().value as string);
      cache.set(key, { text, at: Date.now() });
    }
    return Response.json({ text, language: to });
  }),
});
