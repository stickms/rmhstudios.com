/** Contract for `GET /api/library/albums/$slug`: one album, as its viewer draws it. Client-safe. */
import type { Album } from '@/lib/albums';
import { endpoint } from '@/lib/contract/endpoint';

export const libraryAlbumApi = endpoint<{
  res: {
    album: Album;
    /** The share picture (`ogCardPath`), whose version only the app knows. */
    card: string;
  };
}>()({
  method: 'GET',
  path: '/api/library/albums/$slug',
});
