/** Contract for `GET /api/library/albums/$albumId`: what the Rust album viewer is drawn from. Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { Album } from '@/lib/albums';

export const libraryAlbumApi = endpoint<{
  res: {
    album: Album;
    /** The share picture (`ogCardPath`), whose version only the app knows. */
    card: string;
  };
}>()({
  method: 'GET',
  path: '/api/library/albums/$albumId',
});
