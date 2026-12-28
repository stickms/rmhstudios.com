import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { db } from '@/lib/db.server';

export const route = apiRoute('/api/coins', {
  GET: defineHandler({}, async ({ session }) => {
    const profile = await db.userProfile.findUnique({
      where: { userId: session.user.id },
      select: { coins: true },
    });

    return Response.json({
      coins: profile?.coins ?? 10,
    });
  }),
});
