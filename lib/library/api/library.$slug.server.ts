import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getBookApi } from '@/lib/library/book.contract';
import { getBook } from '@/lib/library/library.server';
import { defineHandler } from '@/lib/api/handler.server';
import { db } from '@/lib/db.server';
import { deleteObject } from '@/lib/storage/s3.server';
import { logAdminAction } from '@/lib/admin-audit.server';

/**
 * GET    /api/library/$slug — the book as the reader opens it, for anyone; a hidden or missing one is not found
 *        (the check of the /library/$slug loader).
 * DELETE /api/library/$slug — remove an uploaded book (owner or admin only).
 * POST   /api/library/$slug — report an uploaded book (any signed-in user).
 *
 * Only uploaded books (LibraryDocument rows) are addressable here; the static
 * catalog is immutable.
 */
export const route = apiRoute('/api/library/$slug', {
  GET: implement(getBookApi, { auth: 'optional', rateLimit: 'read' }, async ({ params }) => {
    const book = await getBook(params.slug);
    return book ? { book } : Response.json({ error: 'Not found.' }, { status: 404 });
  }),

  DELETE: defineHandler({}, async ({ params, session }) => {
    const doc = await db.libraryDocument.findUnique({ where: { slug: params.slug } });
    if (!doc) {
      return Response.json({ error: 'Not found.' }, { status: 404 });
    }
    const isAdmin = Boolean((session.user as { isAdmin?: boolean }).isAdmin);
    const isOwner = doc.uploadedByUserId === session.user.id;
    if (!isAdmin && !isOwner) {
      return Response.json({ error: 'You can only delete your own uploads.' }, { status: 403 });
    }
    await deleteObject(doc.pdfKey).catch(() => {});
    if (doc.coverKey) await deleteObject(doc.coverKey).catch(() => {});
    await db.libraryDocument.delete({ where: { id: doc.id } });
    // Record admin moderation (deleting a book the admin didn't upload).
    if (isAdmin && !isOwner) {
      await logAdminAction(session.user.id, 'library.delete', {
        targetType: 'LibraryDocument',
        targetId: doc.id,
        detail: doc.title.slice(0, 120),
      });
    }
    return Response.json({ ok: true });
  }),

  POST: defineHandler({}, async ({ params }) => {
    const doc = await db.libraryDocument.findUnique({
      where: { slug: params.slug },
      select: { id: true },
    });
    if (!doc) {
      return Response.json({ error: 'Not found.' }, { status: 404 });
    }
    await db.libraryDocument.update({ where: { id: doc.id }, data: { reported: true } });
    return Response.json({ ok: true });
  }),
});
