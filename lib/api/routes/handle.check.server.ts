import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { db } from '@/lib/db.server';
import { handleSchema } from '@/lib/handle-schema';

export const route = apiRoute('/api/handle/check', {
  GET: defineHandler({}, async ({ request, session }) => {
    const handle = new URL(request.url).searchParams.get('handle');
    if (!handle) {
      return Response.json({ error: 'Missing handle parameter' }, { status: 400 });
    }

    const validation = handleSchema.safeParse(handle);
    if (!validation.success) {
      return Response.json({
        available: false,
        reason: validation.error.issues[0]?.message ?? 'Invalid handle',
      });
    }

    const existing = await db.user.findUnique({
      where: { handle },
      select: { id: true },
    });

    const available = !existing || existing.id === session.user.id;

    return Response.json({ available });
  }),
});
