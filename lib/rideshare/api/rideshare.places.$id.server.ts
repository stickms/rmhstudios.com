import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/rideshare/rideshare.contract';
import { db } from '@/lib/db.server';

export const route = apiRoute('/api/rideshare/places/$id', {
  DELETE: implement(C.deleteSavedPlaceApi, {}, async ({ params, session }) => {
    const result = await db.rideSavedPlace.deleteMany({
      where: { id: params.id, userId: session.user.id },
    });
    if (result.count === 0) {
      return Response.json({ error: 'Place not found' }, { status: 404 });
    }
    return Response.json({ ok: true });
  }),
});
