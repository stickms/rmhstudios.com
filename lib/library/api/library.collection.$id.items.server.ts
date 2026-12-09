import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { addItem, removeItem, reorderItems, type Viewer } from '@/lib/library/collections.server';
import { isSafeLibraryId } from '@/lib/library/keys';

/**
 * /api/library/collection/$id/items
 *   POST   — add a book to the collection ({ bookSlug }).
 *   DELETE — remove a book from the collection ({ bookSlug }).
 *   PATCH  — reorder the collection's books ({ slugs: string[] }).
 * Owner-or-admin only; adding also requires the viewer to own the book (data layer).
 */
/**
 * The viewer the data layer checks ownership against, from the session the wrapper resolved (`auth: 'optional'`).
 * Going through the wrapper's session, not a second `getSession`, is what puts these writes behind its site-ban
 * gate and its cross-site cookie check.
 */
function viewerOf(user: { id: string } | null, isAdmin: boolean): Viewer {
  return user ? { id: user.id, isAdmin } : null;
}

function bookSlugFrom(body: unknown): string {
  const slug = (body as { bookSlug?: unknown })?.bookSlug;
  return typeof slug === 'string' ? slug : '';
}

export const route = apiRoute('/api/library/collection/$id/items', {
  POST: defineHandler({ auth: 'optional', maxBodyBytes: 16 * 1024 }, async ({ request, params, user, isAdmin }) => {
    if (!isSafeLibraryId(params.id)) return Response.json({ error: 'Not found.' }, { status: 404 });
    const viewer = viewerOf(user, isAdmin);
    const slug = bookSlugFrom(await request.json().catch(() => ({})));
    if (!slug) return Response.json({ error: 'No book specified.' }, { status: 400 });
    const result = await addItem(viewer, params.id, slug);
    if (!result.ok) return Response.json({ error: result.error }, { status: result.status });
    return Response.json({ ok: true });
  }),

  // A banned member may still take a book out of their own collection (backing out).
  DELETE: defineHandler(
    { auth: 'optional', allowBanned: true, maxBodyBytes: 16 * 1024 },
    async ({ request, params, user, isAdmin }) => {
      if (!isSafeLibraryId(params.id)) return Response.json({ error: 'Not found.' }, { status: 404 });
      const viewer = viewerOf(user, isAdmin);
      const slug = bookSlugFrom(await request.json().catch(() => ({})));
      if (!slug) return Response.json({ error: 'No book specified.' }, { status: 400 });
      const result = await removeItem(viewer, params.id, slug);
      if (!result.ok) return Response.json({ error: result.error }, { status: result.status });
      return Response.json({ ok: true });
    },
  ),

  // Up to 5,000 slugs: the default JSON cap (1 MB) covers it.
  PATCH: defineHandler({ auth: 'optional', maxBodyBytes: 1_000_000 }, async ({ request, params, user, isAdmin }) => {
    if (!isSafeLibraryId(params.id)) return Response.json({ error: 'Not found.' }, { status: 404 });
    const viewer = viewerOf(user, isAdmin);
    const body = (await request.json().catch(() => ({}))) as { slugs?: unknown };
    const slugs = Array.isArray(body.slugs)
      ? body.slugs.filter((s): s is string => typeof s === 'string')
      : [];
    if (slugs.length === 0 || slugs.length > 5000)
      return Response.json({ error: 'Invalid order.' }, { status: 400 });
    const result = await reorderItems(viewer, params.id, slugs);
    if (!result.ok) return Response.json({ error: result.error }, { status: result.status });
    return Response.json({ ok: true });
  }),
});
