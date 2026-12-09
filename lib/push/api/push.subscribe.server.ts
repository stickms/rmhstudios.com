import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { subscribePushApi, unsubscribePushApi } from '@/lib/push/push.contract';
import { subscribePushBody, unsubscribePushBody } from '@/lib/push/push-schema';
import { prisma } from '@/lib/prisma.server';

/** Push subscriptions one account may hold (one per browser profile it enabled push in). */
const MAX_SUBSCRIPTIONS_PER_USER = 10;

/**
 * POST   /api/push/subscribe — store this browser's push subscription.
 * DELETE /api/push/subscribe — remove it (user turned push off on the device).
 *
 * The endpoint URL is the identity of a subscription; upsert keeps re-subscribes
 * (e.g. after a permission reset) idempotent and re-homes an endpoint if it
 * somehow appears under a different account. The body schema only accepts a
 * browser push service's endpoint (lib/push/push-endpoint.ts), and an account
 * keeps at most MAX_SUBSCRIPTIONS_PER_USER of them: every notification fans out
 * to all of a user's rows, so an unbounded list is an unbounded fan-out.
 */
export const route = apiRoute('/api/push/subscribe', {
  POST: implement(
    subscribePushApi,
    {
      rateLimit: { limit: 10, windowMs: 60_000, prefix: 'push-subscribe' },
      body: subscribePushBody,
      invalid: () => Response.json({ error: 'Invalid subscription' }, { status: 400 }),
    },
    async ({ request, session, body }) => {
      const { endpoint, keys } = body;
      const userId = session.user.id;
      await prisma.$transaction(async (tx) => {
        await tx.pushSubscription.upsert({
          where: { endpoint },
          create: {
            userId,
            endpoint,
            p256dh: keys.p256dh,
            auth: keys.auth,
            userAgent: request.headers.get('user-agent')?.slice(0, 255) ?? null,
          },
          update: {
            userId,
            p256dh: keys.p256dh,
            auth: keys.auth,
          },
        });
        // Keep this endpoint plus the newest others up to the cap; drop the oldest beyond it.
        // bounded: the cap holds every account at MAX_SUBSCRIPTIONS_PER_USER rows, so this is the one row past it
        const overflow = await tx.pushSubscription.findMany({
          where: { userId, endpoint: { not: endpoint } },
          orderBy: { createdAt: 'desc' },
          skip: MAX_SUBSCRIPTIONS_PER_USER - 1,
          select: { id: true },
        });
        if (overflow.length > 0) {
          await tx.pushSubscription.deleteMany({ where: { id: { in: overflow.map((row) => row.id) } } });
        }
      });

      return Response.json({ success: true });
    },
  ),

  DELETE: implement(
    unsubscribePushApi,
    // Turning notifications off stays open to a banned member.
    { body: unsubscribePushBody, allowBanned: true },
    async ({ session, body }) => {
      await prisma.pushSubscription.deleteMany({
        where: { endpoint: body.endpoint, userId: session.user.id },
      });

      return Response.json({ success: true });
    },
  ),
});
