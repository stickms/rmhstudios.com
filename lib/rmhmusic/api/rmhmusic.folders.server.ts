import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { createFolderApi, listFoldersApi } from '@/lib/rmhmusic/songbook/songbook.contract';
import { folderBody } from '@/lib/rmhmusic/songbook/songbook-schema';
import { createFolder, listFolders } from '@/lib/rmhmusic/songbook/songbook.server';

/** The member's folders (private to them). */
export const route = apiRoute('/api/rmhmusic/folders', {
  GET: implement(listFoldersApi, { rateLimit: 'read' }, async ({ userId }) => ({ folders: await listFolders(userId) })),
  POST: implement(createFolderApi, { rateLimit: 'write', body: folderBody }, async ({ userId, body }) =>
    createFolder(userId, body.name, body.parentId),
  ),
});
