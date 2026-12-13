import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/library/collections.contract';
import { defineHandler } from '@/lib/api/handler.server';
import { updateCollection, deleteCollection, type Viewer } from '@/lib/library/collections.server';
import { isSafeLibraryId } from '@/lib/library/keys';

/**
 * /api/library/collection/$id
 *   PATCH  — rename / re-describe a collection ({ title?, description? }).
 *   DELETE — remove a collection (and its items, by cascade).
 * Owner-or-admin only (enforced in the data layer).
 */
/**
 * The viewer the data layer checks ownership against, from the session the wrapper resolved (`auth: 'optional'`).
 * Going through the wrapper's session, not a second `getSession`, is what puts these writes behind its site-ban
 * gate and its cross-site cookie check.
 */
function viewerOf(user: { id: string } | null, isAdmin: boolean): Viewer {
  return user ? { id: user.id, isAdmin } : null;
}

export const route = apiRoute('/api/library/collection/$id', {
  PATCH: defineHandler({ auth: 'optional', maxBodyBytes: 64 * 1024 }, async ({ request, params, user, isAdmin }) => {
    if (!isSafeLibraryId(params.id)) return Response.json({ error: 'Not found.' }, { status: 404 });
    const viewer = viewerOf(user, isAdmin);
    const body = (await request.json().catch(() => ({}))) as {
      title?: unknown;
      description?: unknown;
    };
    const result = await updateCollection(viewer, params.id, {
      title: typeof body.title === 'string' ? body.title : undefined,
      description: typeof body.description === 'string' ? body.description : undefined,
    });
    if (!result.ok) return Response.json({ error: result.error }, { status: result.status });
    return Response.json({ ok: true, ...result.value });
  }),

  // A banned member may still remove their own collection (backing out), so this one write opts out of the gate.
  DELETE: implement(
    C.deleteLibraryCollectionApi,
    { auth: 'optional', allowBanned: true },
    async ({ params, user, isAdmin }) => {
      if (!isSafeLibraryId(params.id)) return Response.json({ error: 'Not found.' }, { status: 404 });
      const viewer = viewerOf(user, isAdmin);
      const result = await deleteCollection(viewer, params.id);
      if (!result.ok) return Response.json({ error: result.error }, { status: result.status });
      return Response.json({ ok: true });
    },
  ),
});
