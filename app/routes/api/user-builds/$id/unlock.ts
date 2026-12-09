import { isAppError, refusalBody } from '@/lib/errors/codes';
import { notice } from '@/lib/notifications/notice-keys';
import { createFileRoute } from '@tanstack/react-router';
import { z } from 'zod';
import { auth } from '@/lib/auth';
import { bannedWriteRefusal } from '@/lib/api/handler.server';
import { prisma } from '@/lib/prisma.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { transferCoins } from '@/lib/economy/ledger.server';
import { createNotification } from '@/lib/notifications.server';
import { grantAchievement } from '@/lib/achievements/engine.server';

/**
 * POST /api/user-builds/$id/unlock — pay a build's price (coins → creator,
 * minus a 10% platform fee burned as a sink) to permanently reveal its
 * readme/repo/demo. Idempotent for owners, free builds, and prior buyers.
 *
 * The body carries `expectedPrice`, the price the buyer was shown. The charge is
 * taken only at that price, re-read under a row lock inside the transaction, so
 * a seller who raises the price between page load and click charges nothing
 * (409 BUILD_PRICE_CHANGED with the current price). A PRIVATE build answers as a
 * missing one to anyone but its owner or an admin, as the detail route does.
 */
const FEE_RATE = 0.1;

const unlockBody = z.object({
  expectedPrice: z.number().int().min(0).max(1_000_000),
});

/** Thrown inside the transaction when the stored price is not the one the buyer saw; nothing is charged. */
class PriceChanged extends Error {
  readonly price: number;
  constructor(price: number) {
    super('BUILD_PRICE_CHANGED');
    this.price = price;
  }
}

const buildSelect = {
  id: true,
  userId: true,
  price: true,
  visibility: true,
  readme: true,
  repoUrl: true,
  demoUrl: true,
} as const;

export const Route = createFileRoute('/api/user-builds/$id/unlock')({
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
          const { allowed } = rateLimit(ip, { limit: 20, windowMs: 60_000, prefix: 'build-unlock' });
          if (!allowed) return Response.json({ error: 'Too many requests' }, { status: 429 });

          const parsed = unlockBody.safeParse(await request.json().catch(() => null));
          if (!parsed.success) return Response.json({ ...refusalBody('INVALID_INPUT') }, { status: 400 });
          const { expectedPrice } = parsed.data;

          const userId = session.user.id;
          const isAdmin = Boolean((session.user as { isAdmin?: boolean }).isAdmin);
          const build =
            (await prisma.userBuild.findUnique({ where: { id: params.id }, select: buildSelect })) ??
            // Allow slug lookups too.
            (await prisma.userBuild.findUnique({ where: { slug: params.id }, select: buildSelect }));
          // A private build looks like a missing one to everyone but its owner (and an admin).
          if (!build || (build.visibility === 'PRIVATE' && build.userId !== userId && !isAdmin)) {
            return Response.json({ ...refusalBody('BUILD_NOT_FOUND') }, { status: 404 });
          }
          return await doUnlock(build, userId, session.user.name ?? 'Someone', expectedPrice);
        } catch (error) {
          if (error instanceof PriceChanged) {
            return Response.json({ ...refusalBody('BUILD_PRICE_CHANGED'), price: error.price }, { status: 409 });
          }
          if (error instanceof Error && error.message === 'INSUFFICIENT_COINS') {
            return Response.json({ ...refusalBody('COINS_NOT_ENOUGH') }, { status: 400 });
          }
          // A named refusal from the ledger (the post-recovery hold, the
          // spending budget) carries its own status and code.
          if (isAppError(error)) return Response.json(error.toBody(), { status: error.status });
          console.error('Build unlock error:', error);
          return Response.json({ error: 'Internal Server Error' }, { status: 500 });
        }
      },
    },
  },
});

async function doUnlock(
  build: { id: string; userId: string; price: number | null; readme: string | null; repoUrl: string | null; demoUrl: string | null },
  userId: string,
  buyerName: string,
  expectedPrice: number,
) {
  const reveal = { readme: build.readme, repoUrl: build.repoUrl, demoUrl: build.demoUrl };

  if (build.userId === userId || (build.price ?? 0) <= 0) {
    return Response.json({ success: true, ...reveal, alreadyUnlocked: true });
  }

  const already = await prisma.buildUnlock.findUnique({
    where: { userId_buildId: { userId, buildId: build.id } },
    select: { id: true },
  });
  if (already) return Response.json({ success: true, ...reveal, alreadyUnlocked: true });

  const { price, sellerId } = await prisma.$transaction(async (tx) => {
    // The price and seller are read again under a row lock, so a PATCH racing this
    // unlock waits for it, and the charge is the price the buyer was shown or nothing.
    const [row] = await tx.$queryRaw<{ price: number | null; userId: string }[]>`
      SELECT "price", "userId" FROM "user_build" WHERE "id" = ${build.id} FOR UPDATE`;
    const current = row?.price ?? 0;
    if (!row || current !== expectedPrice) throw new PriceChanged(current);
    // Free now (or the caller now owns it): nothing to charge.
    if (current <= 0 || row.userId === userId) return { price: 0, sellerId: row.userId };

    // Was a read-then-decrement (racy: two concurrent unlocks could both pass
    // the balance check and overdraw) that also recorded only the seller's
    // payout — the platform fee left circulation with no ledger row, so the
    // ledger could never be reconciled against balances. transferCoins does
    // both halves atomically and writes the fee as its own sink row.
    await transferCoins(userId, row.userId, current, {
      tx,
      fee: Math.floor(current * FEE_RATE),
      type: 'PURCHASE',
      entityType: 'build',
      entityId: build.id,
      note: 'Build unlock',
      // A build can only be unlocked once, so the pair is a natural dedupe key:
      // a double-clicked unlock charges exactly once.
      idempotencyKey: `build-unlock:${userId}:${build.id}`,
    });
    await tx.buildUnlock.create({ data: { userId, buildId: build.id, pricePaid: current } });
    return { price: current, sellerId: row.userId };
  });
  if (price <= 0) return Response.json({ success: true, ...reveal, alreadyUnlocked: true });

  await createNotification({
    userId: sellerId,
    actorId: userId,
    type: 'SYSTEM',
    entityType: 'build',
    entityId: build.id,
    preview: notice('build-unlocked', { name: buyerName, price }),
  }).catch(() => {});
  await grantAchievement(sellerId, 'creator.first_sale').catch(() => {});

  return Response.json({ success: true, ...reveal });
}
