import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/library/collections.contract';
import { defineHandler } from '@/lib/api/handler.server';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import {
  listCollectionsView,
  createCollection,
  type Viewer,
} from '@/lib/library/collections.server';

/**
 * /api/library/collections
 *   GET  — list all visible collections, resolved for display, with a per-row
 *          `canEdit` flag for the current viewer.
 *   POST — create a collection owned by the signed-in user ({ title, description }).
 */
/**
 * The viewer the data layer checks ownership against, from the session the wrapper resolved (`auth: 'optional'`).
 * Going through the wrapper's session, not a second `getSession`, is what puts these writes behind its site-ban
 * gate and its cross-site cookie check.
 */
function viewerOf(user: { id: string } | null, isAdmin: boolean): Viewer {
  return user ? { id: user.id, isAdmin } : null;
}

export const route = apiRoute('/api/library/collections', {
  GET: implement(C.listLibraryCollectionsApi, { auth: 'optional' }, async ({ user, isAdmin }) => {
    const viewer = viewerOf(user, isAdmin);
    const collections = await listCollectionsView(viewer);
    return Response.json({ collections });
  }),

  // The cap bounds the body the handler reads itself (a title and a short description).
  POST: defineHandler({ auth: 'optional', maxBodyBytes: 64 * 1024 }, async ({ request, user, isAdmin }) => {
    const viewer = viewerOf(user, isAdmin);
    if (!viewer) return Response.json({ error: 'You must be signed in.' }, { status: 401 });

    const ip = getClientIp(request);
    const { allowed } = rateLimit(ip, {
      limit: 20,
      windowMs: 10 * 60_000,
      prefix: 'library-collection',
    });
    if (!allowed)
      return Response.json({ error: 'Too many requests. Try again later.' }, { status: 429 });

    const body = (await request.json().catch(() => ({}))) as {
      title?: unknown;
      description?: unknown;
    };
    const result = await createCollection(viewer, {
      title: String(body.title ?? ''),
      description: typeof body.description === 'string' ? body.description : '',
    });
    if (!result.ok) return Response.json({ error: result.error }, { status: result.status });
    return Response.json(result.value, { status: 201 });
  }),
});
