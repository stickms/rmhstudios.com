import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { searchSongsApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { searchQuery } from '@/lib/rmhmusic/songbook/songbook-schema';
import { searchPublic } from '@/lib/rmhmusic/songbook/songbook.server';

/** `GET /api/rmhmusic/songbook/search`: public songs only. */
export const route = apiRoute('/api/rmhmusic/songbook/search', {
  GET: implement(searchSongsApi, { rateLimit: 'read', query: searchQuery }, async ({ userId, query }) =>
    searchPublic(userId, query),
  ),
});
