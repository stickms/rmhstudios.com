import { createFileRoute } from '@tanstack/react-router';
import { defineHandler } from '@/lib/api/handler.server';
import { getSpace } from '@/lib/spaces.server';

/**
 * GET /api/spaces/$id — one space (plus post-end transcript when recordChat).
 * Public read: the room page is SSR-able for signed-out visitors. The viewer is
 * resolved only so a space in a private community reads as not found to anyone
 * but its members.
 */
export const Route = createFileRoute('/api/spaces/$id/')({
  server: {
    handlers: {
      GET: defineHandler({ auth: 'optional' }, async ({ params, userId }) => {
        const space = await getSpace(params.id, userId);
        if (!space) return Response.json({ error: 'Not found' }, { status: 404 });
        return Response.json({ space });
      }),
    },
  },
});
