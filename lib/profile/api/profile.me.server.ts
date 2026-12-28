import { refusalBody } from '@/lib/errors/codes';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/profile/profile-extras.contract';
import { db } from '@/lib/db.server';
import { resolveUserDisplay } from '@/lib/user-display';

export const route = apiRoute('/api/profile/me', {
  GET: implement(C.getMyProfileDisplayApi, {}, async ({ session }) => {
    const user = await db.user.findUnique({
      where: { id: session.user.id },
      select: {
        name: true,
        image: true,
        handle: true,
        profile: {
          select: {
            displayName: true,
            customImage: true,
          },
        },
      },
    });

    if (!user) {
      return Response.json({ ...refusalBody('MESSAGE_USER_NOT_FOUND') }, { status: 404 });
    }

    const resolved = resolveUserDisplay(user);
    return Response.json({
      name: resolved.name,
      image: resolved.image || '/images/social/default_avatar.png',
      handle: user.handle,
    });
  }),
});
