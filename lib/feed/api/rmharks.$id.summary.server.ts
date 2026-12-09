import { refusalBody } from '@/lib/errors/codes';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import type { RateLimitSpec } from '@/lib/api/handler.server';
import { prisma } from '@/lib/prisma.server';
import { cached } from '@/lib/cached.server';
import { envCap, takeGlobalAiUnit, type GlobalAiCaps } from '@/lib/ai/global-cap.server';
import { summarizeThread, isSummarizerConfigured } from '@/lib/ai/summarize.server';
import { canReadThread } from '@/lib/feed/audience.server';
import { isLocked } from '@/lib/feed/map-feed-item.server';
import { postSummaryApi } from '@/lib/feed/rmhark-actions.contract';

type AuthorShape = {
  name: string | null;
  handle: string | null;
  profile: { displayName: string | null } | null;
};
const nameOf = (u: AuthorShape | null) => u?.profile?.displayName || u?.name || u?.handle || 'user';
const authorSelect = {
  name: true,
  handle: true,
  profile: { select: { displayName: true } },
} as const;

/** How long a thread's summary is served before it is written again. */
const TTL_MS = 10 * 60 * 1000;

/** Per IP, shared across processes by the wrapper (it was a per-process count keyed by the exact address). */
const SUMMARY_RATE_LIMIT: RateLimitSpec = { policy: 'ai', limit: 10, windowMs: 60_000, prefix: 'thread-summary' };

/**
 * Anyone may ask, signed in or not, so the model calls also have a site-wide ceiling: per minute and per day, across
 * every caller and process (`lib/ai/global-cap.server.ts`).
 */
const SUMMARY_CAPS: GlobalAiCaps = {
  prefix: 'thread-summary',
  perMinute: envCap('THREAD_SUMMARY_PER_MINUTE', 60),
  perDay: envCap('THREAD_SUMMARY_DAILY_CAP', 2000),
};

type SummaryOutcome =
  | { kind: 'summary'; summary: string }
  | { kind: 'none' }
  | { kind: 'too_short' }
  | { kind: 'busy'; retryAfter: number };

/** Read the thread and ask the model, inside the site-wide allowance. Only a written summary is cached. */
async function writeSummary(id: string, post: { content: string; user: AuthorShape | null }): Promise<SummaryOutcome> {
  const comments = await prisma.rMHarkComment.findMany({
    where: { rmheetId: id, deletedAt: null },
    orderBy: { createdAt: 'asc' },
    take: 80,
    select: { content: true, user: { select: authorSelect } },
  });
  if (comments.length < 3) return { kind: 'too_short' };

  const unit = await takeGlobalAiUnit(SUMMARY_CAPS);
  if (!unit.allowed) return { kind: 'busy', retryAfter: unit.retryAfter };

  const summary = await summarizeThread({
    post: { author: nameOf(post.user), content: post.content },
    comments: comments.map((c) => ({ author: nameOf(c.user), content: c.content })),
  });
  return summary ? { kind: 'summary', summary } : { kind: 'none' };
}

/** GET /api/rmharks/$id/summary — AI summary of a post's comment thread. */
export const route = apiRoute('/api/rmharks/$id/summary', {
  GET: implement(postSummaryApi, { auth: 'optional', rateLimit: SUMMARY_RATE_LIMIT }, async ({ params, userId }) => {
    if (!isSummarizerConfigured()) {
      return Response.json({ error: 'Summaries are not available' }, { status: 503 });
    }

    const { id } = params;

    // Authorize the viewer BEFORE reading (or serving cached) content — the
    // summary revealed the substance of PRIVATE/paywalled posts otherwise.
    const viewerId = userId;
    const post = await prisma.rMHark.findUnique({
      where: { id },
      select: {
        content: true,
        userId: true,
        audience: true,
        communityId: true,
        deletedAt: true,
        unlockPrice: true,
        unlocks: { where: { userId: viewerId ?? '' }, select: { id: true } },
        user: { select: authorSelect },
      },
    });
    if (!post) return Response.json({ ...refusalBody('POST_NOT_FOUND') }, { status: 404 });
    if (
      !(await canReadThread(
        {
          userId: post.userId,
          audience: post.audience,
          deletedAt: post.deletedAt,
          communityId: post.communityId,
        },
        viewerId,
      ))
    ) {
      return Response.json({ ...refusalBody('POST_NOT_FOUND') }, { status: 404 });
    }
    if (isLocked(post, viewerId)) {
      return Response.json({ ...refusalBody('POST_LOCKED') }, { status: 403 });
    }

    // Cache is keyed by post id and only reached after authorization above. Shared across processes (Redis), and
    // concurrent asks for one thread share one model call.
    const outcome = await cached(`thread-summary:${id}`, TTL_MS, () => writeSummary(id, post), {
      shouldCache: (v) => (v as SummaryOutcome).kind === 'summary',
    });

    if (outcome.kind === 'too_short') return Response.json({ summary: null, reason: 'too_short' });
    if (outcome.kind === 'busy') {
      return Response.json(
        { error: 'Summaries are not available' },
        { status: 503, headers: { 'Retry-After': String(outcome.retryAfter) } },
      );
    }
    return Response.json({ summary: outcome.kind === 'summary' ? outcome.summary : null });
  }),
});
