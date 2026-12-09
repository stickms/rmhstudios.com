import { isAppError, refusalBody } from '@/lib/errors/codes';
import { notice } from '@/lib/notifications/notice-keys';
import { createFileRoute } from '@tanstack/react-router';
import { auth } from '@/lib/auth';
import { bannedWriteRefusal } from '@/lib/api/handler.server';
import { prisma } from '@/lib/prisma.server';
import { transferCoins } from '@/lib/economy/ledger.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { canReadThread } from '@/lib/feed/audience.server';
import { createNotification } from '@/lib/notifications.server';

/**
 * POST /api/rmharks/$id/unlock — pay the post's unlock price (coins → author)
 * to permanently reveal its content. Idempotent: returns content if already
 * unlocked or if the post is free.
 */
export const Route = createFileRoute('/api/rmharks/$id/unlock')({
  server: {
    handlers: {
      POST: async ({ request, params }) => {
        try {
          const session = await auth.api.getSession({ headers: request.headers });
          if (!session) return Response.json({ error: 'Unauthorized' }, { status: 401 });
          // A site ban refuses this write, as the API wrapper's gate does (403 ACCOUNT_SUSPENDED).
          const banned = bannedWriteRefusal(session.user);
          if (banned) return banned;

          const ip = getClientIp(request);
          const { allowed } = rateLimit(ip, { limit: 20, windowMs: 60_000, prefix: 'post-unlock' });
          if (!allowed) return Response.json({ error: 'Too many requests' }, { status: 429 });

          const { id } = params;
          const userId = session.user.id;

          const post = await prisma.rMHark.findUnique({
            where: { id },
            select: {
              id: true,
              userId: true,
              unlockPrice: true,
              content: true,
              deletedAt: true,
              audience: true,
              communityId: true,
            },
          });
          // The "free post" and "already unlocked" answers below return the post's text, so
          // the viewer must be allowed to see the post at all (and must not be charged for
          // one they cannot): the route used to return any post's content to anyone.
          if (!post || !(await canReadThread(post, userId))) {
            return Response.json({ ...refusalBody('POST_NOT_FOUND') }, { status: 404 });
          }

          // Author or free post — nothing to pay.
          if (post.userId === userId || !post.unlockPrice || post.unlockPrice <= 0) {
            return Response.json({ success: true, content: post.content, alreadyUnlocked: true });
          }

          const already = await prisma.postUnlock.findUnique({
            where: { userId_rmheetId: { userId, rmheetId: id } },
            select: { id: true },
          });
          if (already) {
            return Response.json({ success: true, content: post.content, alreadyUnlocked: true });
          }

          const price = post.unlockPrice;
          await prisma.$transaction(async (tx) => {
            // Was read-then-decrement: two concurrent unlocks could both read
            // the same balance, both pass the check and both decrement. The
            // guard now lives inside the UPDATE. A post unlocks once per user,
            // so that pair is a natural idempotency key.
            await transferCoins(userId, post.userId, price, {
              tx,
              type: 'PURCHASE',
              entityType: 'rmhark',
              entityId: id,
              note: 'Post unlock',
              idempotencyKey: `post-unlock:${userId}:${id}`,
            });
            await tx.postUnlock.create({ data: { userId, rmheetId: id, pricePaid: price } });
          });

          await createNotification({
            userId: post.userId,
            actorId: userId,
            type: 'SYSTEM',
            entityType: 'rmhark',
            entityId: id,
            preview: notice('post-unlocked', { name: session.user.name ?? 'Someone', price }),
          });

          return Response.json({ success: true, content: post.content });
        } catch (error) {
          if (error instanceof Error && error.message === 'INSUFFICIENT_COINS') {
            return Response.json({ ...refusalBody('COINS_NOT_ENOUGH') }, { status: 400 });
          }
          // A named refusal from the ledger (the post-recovery hold, the
          // spending budget) carries its own status and code.
          if (isAppError(error)) return Response.json(error.toBody(), { status: error.status });
          console.error('Post unlock error:', error);
          return Response.json({ error: 'Internal Server Error' }, { status: 500 });
        }
      },
    },
  },
});
