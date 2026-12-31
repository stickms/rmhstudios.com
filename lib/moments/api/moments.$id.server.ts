/** GET /api/moments/$id: a moment its owner shared. Public, as its page is. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getMoment } from '@/lib/moments.server';
import { getMomentApi } from '@/lib/moments.contract';

export const route = apiRoute('/api/moments/$id', {
  GET: implement(getMomentApi, { auth: 'none' }, async ({ params }) => {
    const moment = await getMoment(params.id);
    if (!moment) return Response.json({ error: 'Not found' }, { status: 404 });
    return { moment };
  }),
});
