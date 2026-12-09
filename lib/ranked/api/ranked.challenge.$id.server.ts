import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { actOnRankedChallengeApi } from '@/lib/ranked/ranked.contract';
import { prisma } from '@/lib/prisma.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { z } from 'zod';
import { applyChallengeResult } from '@/lib/ranked/engine.server';

/**
 * POST /api/ranked/challenge/$id — act on a challenge.
 *   { action: 'accept' | 'decline' }                 (opponent only)
 *   { action: 'report', result: 'win'|'loss'|'draw' } (either participant)
 * 'win'/'loss' are from the reporter's perspective.
 *
 * A result still comes from one reporter (two-sided confirmation needs a schema change and is tracked separately), so
 * how much one pair can move each other's rating is bounded: only the first {@link PAIR_RATED_PER_DAY} results a pair
 * of accounts settles in a game within a day are rated. Later ones still resolve the challenge, with no Elo change,
 * which stops a member and an alt (or a member and a victim) farming a rating by repeating create/accept/report.
 */
/** Rated results one pair of accounts can settle in one game per rolling day. */
const PAIR_RATED_PER_DAY = 2;
const PAIR_WINDOW_MS = 24 * 60 * 60 * 1000;

const schema = z.discriminatedUnion('action', [
  z.object({ action: z.literal('accept') }),
  z.object({ action: z.literal('decline') }),
  z.object({ action: z.literal('report'), result: z.enum(['win', 'loss', 'draw']) }),
]);

export const route = apiRoute('/api/ranked/challenge/$id', {
  POST: implement(
    actOnRankedChallengeApi,
    { body: schema, allowEmptyBody: true },
    async ({ request, params, session, body }) => {
      const userId = session.user.id;

      const ip = getClientIp(request);
      const { allowed } = rateLimit(ip, { limit: 30, windowMs: 60_000, prefix: 'ranked-act' });
      if (!allowed) return Response.json({ error: 'Too many requests' }, { status: 429 });
      // Per account too: changing address does not buy a member more reports.
      const perUser = rateLimit(userId, { limit: 30, windowMs: 60_000, prefix: 'ranked-act-user' });
      if (!perUser.allowed) return Response.json({ error: 'Too many requests' }, { status: 429 });

      const challenge = await prisma.rankedChallenge.findUnique({ where: { id: params.id } });
      if (!challenge) return Response.json({ error: 'Not found' }, { status: 404 });

      const isOpponent = challenge.opponentId === userId;
      const isChallenger = challenge.challengerId === userId;
      if (!isOpponent && !isChallenger)
        return Response.json({ error: 'Not your challenge' }, { status: 403 });

      if (body.action === 'accept' || body.action === 'decline') {
        if (!isOpponent)
          return Response.json(
            { error: 'Only the challenged player can respond' },
            { status: 403 },
          );
        if (challenge.status !== 'pending')
          return Response.json({ error: 'Already responded' }, { status: 409 });
        // CAS on 'pending': a double-tap or accept-vs-decline race cannot
        // flip an already-answered (or already-reported) challenge.
        const responded = await prisma.rankedChallenge.updateMany({
          where: { id: challenge.id, status: 'pending' },
          data: {
            status: body.action === 'accept' ? 'accepted' : 'declined',
            ...(body.action === 'decline' ? { resolvedAt: new Date() } : {}),
          },
        });
        if (responded.count === 0)
          return Response.json({ error: 'Already responded' }, { status: 409 });
        return Response.json({ success: true });
      }

      // report
      if (challenge.status !== 'accepted') {
        return Response.json({ error: 'Challenge must be accepted first' }, { status: 409 });
      }
      // Map the reporter's result to an absolute winnerId (null = draw).
      let winnerId: string | null;
      if (body.result === 'draw') winnerId = null;
      else if (body.result === 'win') winnerId = userId;
      else winnerId = isChallenger ? challenge.opponentId : challenge.challengerId;

      // Atomically claim the accepted→done transition. Without this, two
      // concurrent reports both passed the status check and applied the ELO
      // result twice. Only the request that actually flips the row proceeds.
      // NOTE: this still trusts a single reporter ("first report wins"); true
      // integrity requires two-sided confirmation or server-authoritative match
      // results — tracked as a follow-up.
      const claimed = await prisma.rankedChallenge.updateMany({
        where: { id: challenge.id, status: 'accepted' },
        data: { status: 'done', winnerId, resolvedAt: new Date() },
      });
      if (claimed.count === 0) {
        return Response.json({ error: 'Challenge already resolved' }, { status: 409 });
      }

      // Pair cap: results this pair already settled in this game today, either way round, this one excluded.
      const recent = await prisma.rankedChallenge.count({
        where: {
          id: { not: challenge.id },
          game: challenge.game,
          status: 'done',
          resolvedAt: { gte: new Date(Date.now() - PAIR_WINDOW_MS) },
          OR: [
            { challengerId: challenge.challengerId, opponentId: challenge.opponentId },
            { challengerId: challenge.opponentId, opponentId: challenge.challengerId },
          ],
        },
      });
      if (recent >= PAIR_RATED_PER_DAY) {
        return Response.json({ success: true, rated: false });
      }

      const result = await applyChallengeResult({
        game: challenge.game,
        challengerId: challenge.challengerId,
        opponentId: challenge.opponentId,
        winnerId,
      });

      return Response.json({ success: true, rated: true, ...result });
    },
  ),
});
