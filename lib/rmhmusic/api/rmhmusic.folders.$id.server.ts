import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deleteFolderApi, renameFolderApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { renameFolderBody } from '@/lib/rmhmusic/songbook/songbook-schema';
import { deleteFolder, renameFolder } from '@/lib/rmhmusic/songbook/songbook.server';

/** Rename or delete one of the member's folders. Deleting keeps the songs. */
export const route = apiRoute('/api/rmhmusic/folders/$id', {
  PATCH: implement(renameFolderApi, { rateLimit: 'write', body: renameFolderBody }, async ({ userId, params, body }) =>
    renameFolder(userId, params.id, body.name),
  ),
  DELETE: implement(deleteFolderApi, { rateLimit: 'write' }, async ({ userId, params }) => {
    await deleteFolder(userId, params.id);
    return { ok: true as const };
  }),
});
