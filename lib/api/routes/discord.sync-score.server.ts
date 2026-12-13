import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { prisma } from '@/lib/prisma.server';
import { getClientIp } from '@/lib/rate-limit';
import { verifyDiscordActivityToken } from '@/lib/discord/verify-activity-token.server';
import { lightsOutMinimumMoves, scoreDayRefusal } from '@/lib/daily-puzzles/score-bounds';

/**
 * Discord Activity score sync endpoint.
 * Verifies the Discord access token, looks up the linked rmhstudios account,
 * and saves the daily puzzle score on behalf of that user.
 */
export const route = apiRoute('/api/discord/sync-score', {
  POST: defineHandler(
    { auth: 'none', rateLimit: { limit: 10, windowMs: 60_000, prefix: 'discord-sync-score' } },
    async ({ request }) => {
      try {
        const body = await request.json();
        const { accessToken, dateKey, moves, hintUsed, dnf, resultJson } = body;

        if (!accessToken || typeof accessToken !== 'string') {
          return Response.json({ error: 'Missing access token' }, { status: 400 });
        }
        if (typeof dateKey !== 'string' || !/^\d{4}-\d{2}-\d{2}$/.test(dateKey)) {
          return Response.json({ error: 'Invalid date' }, { status: 400 });
        }
        // The Activity sends the player's local day, which can run one ahead of New York; never further, and never
        // older than the window the site's own score route takes.
        if (scoreDayRefusal(dateKey, Date.now(), 1) !== null) {
          return Response.json({ error: 'Date out of range' }, { status: 400 });
        }

        // Verify the Discord token and get the Discord user ID. The token must be
        // one Discord issued to OUR Activity application: `/users/@me` accepts any
        // app's token, which would let any third-party "Login with Discord" site
        // write scores to the linked RMH account. The shared verifier also caches
        // by token hash, remembers refusals and budgets unseen tokens per IP.
        const identity = await verifyDiscordActivityToken(accessToken, getClientIp(request));
        if (!identity) {
          return Response.json({ error: 'Invalid Discord token' }, { status: 401 });
        }
        const discordId = identity.discordId;

        // Find the linked rmhstudios account
        const account = await prisma.account.findFirst({
          where: {
            providerId: 'discord',
            accountId: discordId,
          },
          select: { userId: true },
        });

        if (!account) {
          return Response.json({ error: 'No linked account found' }, { status: 404 });
        }

        const userId = account.userId;
        const gameMode = 'lights-out';
        const isDnf = dnf === true;
        const moveCount = isDnf ? 0 : typeof moves === 'number' ? moves : parseInt(moves, 10);

        if (!isDnf && (Number.isNaN(moveCount) || moveCount < 1 || moveCount > 999)) {
          return Response.json({ error: 'Invalid moves' }, { status: 400 });
        }
        // Fewer presses than that day's board needs is not a solve.
        if (!isDnf && moveCount < (lightsOutMinimumMoves(dateKey) ?? 1)) {
          return Response.json({ error: 'Invalid moves' }, { status: 400 });
        }

        const existing = await prisma.dailyPuzzleScore.findUnique({
          where: {
            userId_gameMode_dateKey: { userId, gameMode, dateKey },
          },
        });

        if (existing) {
          if (isDnf) {
            return Response.json({ success: true, improved: false });
          }
          if (existing.dnf) {
            await prisma.dailyPuzzleScore.update({
              where: { id: existing.id },
              data: { moves: moveCount, hintUsed: hintUsed === true, dnf: false, resultJson },
            });
            return Response.json({ success: true, improved: true });
          }
          if (moveCount > (existing.moves ?? Infinity)) {
            return Response.json({ success: true, improved: false });
          }
          await prisma.dailyPuzzleScore.update({
            where: { id: existing.id },
            data: { moves: moveCount, hintUsed: hintUsed === true, resultJson },
          });
          return Response.json({ success: true, improved: true });
        }

        await prisma.dailyPuzzleScore.create({
          data: {
            userId,
            gameMode,
            dateKey,
            moves: moveCount,
            hintUsed: hintUsed === true,
            dnf: isDnf,
            resultJson,
          },
        });

        return Response.json({ success: true, created: true });
      } catch (e) {
        console.error('Discord sync-score error:', e);
        return Response.json({ error: 'Internal Server Error' }, { status: 500 });
      }
    },
  ),
});
