import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { createSongApi, listMySongsApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { createSongBody, mineQuery } from '@/lib/rmhmusic/songbook/songbook-schema';
import { createSong, listMine } from '@/lib/rmhmusic/songbook/songbook.server';

/** `GET`: the member's own songs. `POST`: save a new song (private until the member publishes it). */
export const route = apiRoute('/api/rmhmusic/songbook', {
  GET: implement(listMySongsApi, { rateLimit: 'read', query: mineQuery }, async ({ userId, query }) =>
    listMine(userId, query),
  ),
  POST: implement(createSongApi, { rateLimit: 'write', body: createSongBody }, async ({ userId, body }) =>
    createSong(userId, body),
  ),
});
