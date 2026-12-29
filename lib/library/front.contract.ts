/** Contract for `GET /api/library/front`: what `/library` is drawn from. Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { loadLibraryFront } from '@/lib/library/front.server';

export const libraryFrontApi = endpoint<{
  res: Awaited<ReturnType<typeof loadLibraryFront>>;
}>()({
  method: 'GET',
  path: '/api/library/front',
});
