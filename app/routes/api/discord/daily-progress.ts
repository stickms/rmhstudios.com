import { createFileRoute } from '@tanstack/react-router';
import { z } from 'zod';
import { defineHandler } from '@/lib/api/handler.server';
import { prisma } from '@/lib/prisma.server';
import { getClientIp } from '@/lib/rate-limit';
import { bearerToken, verifyDiscordActivityToken } from '@/lib/discord/verify-activity-token.server';

/**
 * Tracks per-user daily puzzle progress (grid state + moves).
 * Keyed by discordId + dateKey — persists across guilds and devices.
 *
 * The `discordId` is derived server-side from the caller's verified Discord
 * access token — NEVER trusted from the request — so one player can't read or
 * overwrite another's progress by supplying an arbitrary (public) snowflake.
 *
 * Verification is `verifyDiscordActivityToken`: the token must be one Discord
 * issued to OUR Activity application (a `/users/@me` check accepts any app's
 * token), verdicts are cached by the token's hash (progress is saved on every
 * move), refused tokens are remembered, and unseen tokens are budgeted per IP so
 * random tokens cannot make this server spray Discord with invalid requests.
 */

/** Read the Discord access token from the Authorization header, else the POST body's field. */
function tokenFromRequest(request: Request, bodyToken?: unknown): string | null {
  const header = bearerToken(request.headers);
  if (header) return header;
  if (typeof bodyToken === 'string' && bodyToken) return bodyToken;
  return null;
}

async function resolveDiscordId(request: Request, bodyToken?: unknown): Promise<string | null> {
  const token = tokenFromRequest(request, bodyToken);
  if (!token) return null;
  const identity = await verifyDiscordActivityToken(token, getClientIp(request));
  return identity?.discordId ?? null;
}

const getQuery = z.object({
  dateKey: z.string().regex(/^\d{4}-\d{2}-\d{2}$/),
});

export const Route = createFileRoute('/api/discord/daily-progress')({
  server: {
    handlers: {
      // GET — fetch current progress for the authenticated Discord user + date.
      // The token is read from the Authorization header only (never the query
      // string, which ends up in access logs).
      GET: defineHandler(
        {
          auth: 'none',
          rateLimit: { limit: 60, windowMs: 60_000, prefix: 'daily-progress-get' },
          query: getQuery,
        },
        async ({ request, query: { dateKey } }) => {
          const discordId = await resolveDiscordId(request);
          if (!discordId) {
            return Response.json({ error: 'Invalid or missing Discord token' }, { status: 401 });
          }

          try {
            const progress = await prisma.discordDailyProgress.findUnique({
              where: { discordId_dateKey: { discordId, dateKey } },
            });

            if (!progress) {
              return Response.json({ moves: 0, gridJson: null, completed: false });
            }

            return Response.json({
              moves: progress.moves,
              gridJson: progress.gridJson,
              completed: progress.completed,
              ratingLabel: progress.ratingLabel,
              ratingEmoji: progress.ratingEmoji,
            });
          } catch (e) {
            console.error('Daily progress GET error:', e);
            return Response.json({ moves: 0, gridJson: null, completed: false });
          }
        },
      ),

      // POST — save progress (only accepts moves >= existing to prevent rollback)
      POST: defineHandler(
        { auth: 'none', rateLimit: { limit: 120, windowMs: 60_000, prefix: 'daily-progress' } },
        async ({ request }) => {
          try {
            const body = await request.json();
            const { accessToken, dateKey, gridJson, moves, completed, ratingLabel, ratingEmoji } =
              body;

            const discordId = await resolveDiscordId(request, accessToken);
            if (!discordId) {
              return Response.json({ error: 'Invalid or missing Discord token' }, { status: 401 });
            }
            if (!dateKey || typeof moves !== 'number') {
              return Response.json({ error: 'Missing required fields' }, { status: 400 });
            }

            // Upsert, but only advance moves (never go backwards)
            const existing = await prisma.discordDailyProgress.findUnique({
              where: { discordId_dateKey: { discordId, dateKey } },
              select: { moves: true, completed: true },
            });

            // Don't overwrite a completed puzzle
            if (existing?.completed) {
              return Response.json({ success: true, skipped: 'already-completed' });
            }

            // Don't allow move count to decrease
            if (existing && moves < existing.moves) {
              return Response.json({ success: true, skipped: 'stale' });
            }

            await prisma.discordDailyProgress.upsert({
              where: { discordId_dateKey: { discordId, dateKey } },
              update: {
                gridJson: gridJson ?? '[]',
                moves,
                completed: completed ?? false,
                ...(completed ? { ratingLabel, ratingEmoji } : {}),
              },
              create: {
                discordId,
                dateKey,
                gridJson: gridJson ?? '[]',
                moves,
                completed: completed ?? false,
                ...(completed ? { ratingLabel, ratingEmoji } : {}),
              },
            });

            return Response.json({ success: true });
          } catch (e) {
            console.error('Daily progress POST error:', e);
            return Response.json({ error: 'Internal Server Error' }, { status: 500 });
          }
        },
      ),
    },
  },
});
