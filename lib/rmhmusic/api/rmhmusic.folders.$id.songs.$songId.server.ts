import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { addToFolderApi, removeFromFolderApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { addToFolder, removeFromFolder } from '@/lib/rmhmusic/songbook/songbook.server';

/** Put one of the member's songs in one of their folders, or take it out. */
export const route = apiRoute('/api/rmhmusic/folders/$id/songs/$songId', {
  PUT: implement(addToFolderApi, { rateLimit: 'write' }, async ({ userId, params }) => {
    await addToFolder(userId, params.id, params.songId);
    return { ok: true as const };
  }),
  DELETE: implement(removeFromFolderApi, { rateLimit: 'write' }, async ({ userId, params }) => {
    await removeFromFolder(userId, params.id, params.songId);
    return { ok: true as const };
  }),
});
