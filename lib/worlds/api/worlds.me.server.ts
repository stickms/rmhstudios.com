/** GET /api/worlds/me: who is signed in to the game. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { answered, worldsCaller } from '@/lib/worlds/auth.server';
import { db } from '@/lib/db.server';
import { WorldRefusal } from '@/lib/worlds/auth.server';
import { nameOf, PERSON } from '@/lib/worlds/people.server';
import { whoOf } from '@/lib/worlds/tickets.server';
import { worldsMeApi } from '@/lib/worlds/worlds.contract';

export const route = apiRoute('/api/worlds/me', {
  GET: implement(worldsMeApi, { ...worldsCaller, rateLimit: 'read' }, ({ userId }) =>
    answered(userId, async (me) => {
      const user = await db.user.findUnique({ where: { id: me }, select: PERSON });
      if (!user) throw new WorldRefusal('sign_in');
      return { user: { id: me, name: nameOf(user), handle: user.handle, who: whoOf(me) } };
    }),
  ),
});
