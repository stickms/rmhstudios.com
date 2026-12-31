import { getAlbumBySlug } from '@/lib/albums.server';
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { libraryAlbumApi } from '@/lib/library/album.contract';
import { ogCardPath } from '@/lib/seo';

/**
 * GET /api/library/albums/$albumId — one album, as `/library/albums/$albumId` loads it
 * (`app/routes/library.albums.$albumId.tsx`). Public, as that page is.
 */
export const route = apiRoute('/api/library/albums/$albumId', {
  GET: implement(libraryAlbumApi, { auth: 'none', rateLimit: 'read' }, async ({ params }) => {
    const album = await getAlbumBySlug(params.albumId);
    if (!album) return Response.json({ error: 'Not found.' }, { status: 404 });
    return { album, card: ogCardPath('album', params.albumId) };
  }),
});
