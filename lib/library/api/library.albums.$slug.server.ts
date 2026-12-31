import { notFound } from '@/lib/api/handler.server';
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { getAlbumBySlug } from '@/lib/albums.server';
import { libraryAlbumApi } from '@/lib/library/album.contract';
import { ogCardPath } from '@/lib/seo';

/** GET /api/library/albums/$slug — one album, public like its page. A missing or empty one is a 404. */
export const route = apiRoute('/api/library/albums/$slug', {
  GET: implement(libraryAlbumApi, { auth: 'none', rateLimit: 'read' }, async ({ params }) => {
    const album = await getAlbumBySlug(params.slug);
    return album ? { album, card: ogCardPath('album', params.slug) } : notFound();
  }),
});
