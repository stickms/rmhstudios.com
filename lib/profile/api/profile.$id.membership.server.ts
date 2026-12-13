import { z } from 'zod';
import { refusalBody } from '@/lib/errors/codes';
import { notice } from '@/lib/notifications/notice-keys';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/profile/profile-extras.contract';
import { defineHandler } from '@/lib/api/handler.server';
import { prisma } from '@/lib/prisma.server';
import { joinOrRenewMembership } from '@/lib/memberships.server';
import { createNotification } from '@/lib/notifications.server';

/**
 * POST   /api/profile/$id/membership — become / renew a coin-funded member.
 * DELETE /api/profile/$id/membership — cancel (no refund; keeps access until expiry).
 * $id is the creator's handle or user id.
 *
 * The join body carries `expectedPrice`, the price the member was shown: the creator can change it at any time, so a
 * different current price charges nothing (409 `PRICE_CHANGED` with the current `price`).
 */
const joinBody = z.object({
  expectedPrice: z.number().int().min(1).max(1_000_000),
});

async function resolveCreatorId(idOrHandle: string): Promise<string | null> {
  const byHandle = await prisma.user.findUnique({
    where: { handle: idOrHandle },
    select: { id: true },
  });
  if (byHandle) return byHandle.id;
  const byId = await prisma.user.findUnique({ where: { id: idOrHandle }, select: { id: true } });
  return byId?.id ?? null;
}

export const route = apiRoute('/api/profile/$id/membership', {
  POST: implement(
    C.joinProfileMembershipApi,
    { rateLimit: { limit: 15, windowMs: 60_000, prefix: 'membership-join' }, body: joinBody },
    async ({ params, session, body }) => {
      const creatorId = await resolveCreatorId(params.id);
      if (!creatorId) return Response.json({ error: 'Creator not found' }, { status: 404 });

      const result = await joinOrRenewMembership(creatorId, session.user.id, body.expectedPrice);
      if (!result.ok) {
        if ('priceChanged' in result) {
          return Response.json({ ...refusalBody('PRICE_CHANGED'), price: result.price }, { status: 409 });
        }
        return Response.json({ error: result.error }, { status: result.status });
      }

      // Best-effort: tell the creator they have a new/renewed member.
      void createNotification({
        userId: creatorId,
        actorId: session.user.id,
        type: 'SYSTEM',
        entityType: 'membership',
        entityId: session.user.id,
        preview: notice('member-joined', { name: session.user.name ?? 'Someone' }),
      }).catch(() => {});

      return Response.json({
        success: true,
        expiresAt: result.expiresAt,
        newBalance: result.newBalance,
      });
    },
  ),

  DELETE: defineHandler({}, async ({ params, session }) => {
    const creatorId = await resolveCreatorId(params.id);
    if (!creatorId) return Response.json({ error: 'Creator not found' }, { status: 404 });

    await prisma.creatorMembership.deleteMany({
      where: { creatorId, supporterId: session.user.id },
    });
    return Response.json({ success: true });
  }),
});
