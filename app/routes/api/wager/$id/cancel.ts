import { createFileRoute } from '@tanstack/react-router';
import { auth } from '@/lib/auth';
import { refuseIfBanned } from '@/lib/api/handler.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { cancelWager, WagerError } from '@/lib/wager/wager.server';

export const Route = createFileRoute('/api/wager/$id/cancel')({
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
            limit: 30,
            windowMs: 60_000,
            prefix: 'wager-cancel',
          });
          if (!allowed) return Response.json({ error: 'Too many requests' }, { status: 429 });

          await cancelWager({ matchId: params.id, userId: session.user.id });
          return Response.json({ ok: true });
        } catch (error) {
          if (error instanceof WagerError) {
            return Response.json({ error: error.message }, { status: error.status });
          }
          console.error('Wager cancel error:', error);
          return Response.json({ error: 'Internal Server Error' }, { status: 500 });
        }
      },
    },
  },
});
