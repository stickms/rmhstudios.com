import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { AppError } from '@/lib/errors/codes';
import { deleteSongApi, getSongApi, updateSongApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { updateSongBody } from '@/lib/rmhmusic/songbook/songbook-schema';
import { deleteSong, getSong, updateSong } from '@/lib/rmhmusic/songbook/songbook.server';

/** One song: read it (own, or public and visible), edit or delete it (owner only). */
export const route = apiRoute('/api/rmhmusic/songbook/$id', {
  GET: implement(getSongApi, { rateLimit: 'read' }, async ({ userId, params }) => {
    const song = await getSong(userId, params.id);
    if (!song) throw new AppError('NOT_FOUND');
    return song;
  }),
  PATCH: implement(updateSongApi, { rateLimit: 'write', body: updateSongBody }, async ({ userId, params, body }) =>
    updateSong(userId, params.id, body),
  ),
  DELETE: implement(deleteSongApi, { rateLimit: 'write' }, async ({ userId, params }) => {
    await deleteSong(userId, params.id);
    return { ok: true as const };
  }),
});
