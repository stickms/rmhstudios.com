import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { lockPollSchema } from '@/lib/calendar/schema';
import { lockPoll } from '@/lib/calendar/polls.server';
import { restrictionResponse } from '@/lib/moderation/restrictions.server';

/** POST /api/when/:id/lock — organiser locks in a run (creates the community event if attached). */
export const route = apiRoute('/api/when/$id/lock', {
  POST: defineHandler(
    { rateLimit: 'write', body: lockPollSchema },
    async ({ userId, params, body }) => {
      // Locking in posts a line in the poll's group chat as the organiser and notifies everyone on the poll.
      const blocked = await restrictionResponse(userId, 'message');
      if (blocked) return blocked;
      const result = await lockPoll(params.id, userId, body.startMin, body.endMin);
      if (!result.ok) return Response.json({ error: result.error }, { status: result.status });
      return Response.json(result.value);
    },
  ),
});
