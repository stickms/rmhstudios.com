import { tournamentRefusal } from '@/lib/tournaments/tournament-error';
import { createFileRoute } from '@tanstack/react-router';
import { auth } from '@/lib/auth';
import { refuseIfBanned } from '@/lib/api/handler.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { cancelTournament, TournamentError } from '@/lib/tournaments/tournament.server';

export const Route = createFileRoute('/api/tournaments/$id/cancel')({
  server: {
    handlers: {
      POST: async ({ request, params }) => {
        try {
          const session = await auth.api.getSession({ headers: request.headers });
          if (!session?.user?.id) {
            return Response.json({ error: 'Unauthorized' }, { status: 401 });
          }
          const suspended = refuseIfBanned(request, session.user);
          if (suspended) return suspended;
          const { allowed } = rateLimit(getClientIp(request), {
            limit: 10,
            windowMs: 60_000,
            prefix: 'tournament-cancel',
          });
          if (!allowed) return Response.json({ error: 'Too many requests' }, { status: 429 });

          await cancelTournament({
            tournamentId: params.id,
            byUserId: session.user.id,
            isAdmin: (session.user as { isAdmin?: boolean }).isAdmin,
          });
          return Response.json({ ok: true });
        } catch (error) {
          if (error instanceof TournamentError) {
            return Response.json({ error: error.message, ...tournamentRefusal(error) }, { status: error.status });
          }
          console.error('Tournament cancel error:', error);
          return Response.json({ error: 'Internal Server Error' }, { status: 500 });
        }
      },
    },
  },
});
