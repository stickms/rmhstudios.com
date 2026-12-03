/**
 * Contracts for the songbook endpoints. Client-safe: types come from the zod schemas by `import type`.
 * The rules are `songbook.server.ts`.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type {
  FolderRow,
  SongFull,
  SongPage,
  createSongBody,
  folderBody,
  mineQuery,
  renameFolderBody,
  searchQuery,
  updateSongBody,
} from './songbook-schema';

/** The member's own songs, newest first; `folderId` narrows to one folder. */
export const listMySongsApi = endpoint<{ query: z.infer<typeof mineQuery>; res: SongPage }>()({
  method: 'GET',
  path: '/api/rmhmusic/songbook',
});

export const createSongApi = endpoint<{ body: z.infer<typeof createSongBody>; res: SongFull }>()({
  method: 'POST',
  path: '/api/rmhmusic/songbook',
});

/** Public songs (and nothing private), by title, composer or tag. */
export const searchSongsApi = endpoint<{ query: z.infer<typeof searchQuery>; res: SongPage }>()({
  method: 'GET',
  path: '/api/rmhmusic/songbook/search',
});

export const getSongApi = endpoint<{ res: SongFull }>()({
  method: 'GET',
  path: '/api/rmhmusic/songbook/$id',
});

export const updateSongApi = endpoint<{ body: z.infer<typeof updateSongBody>; res: SongFull }>()({
  method: 'PATCH',
  path: '/api/rmhmusic/songbook/$id',
});

export const deleteSongApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/rmhmusic/songbook/$id',
});

export const listFoldersApi = endpoint<{ res: { folders: FolderRow[] } }>()({
  method: 'GET',
  path: '/api/rmhmusic/folders',
});

export const createFolderApi = endpoint<{ body: z.infer<typeof folderBody>; res: FolderRow }>()({
  method: 'POST',
  path: '/api/rmhmusic/folders',
});

export const renameFolderApi = endpoint<{ body: z.infer<typeof renameFolderBody>; res: FolderRow }>()({
  method: 'PATCH',
  path: '/api/rmhmusic/folders/$id',
});

export const deleteFolderApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/rmhmusic/folders/$id',
});

/** Put a song (the member's own) in a folder. */
export const addToFolderApi = endpoint<{ res: { ok: true } }>()({
  method: 'PUT',
  path: '/api/rmhmusic/folders/$id/songs/$songId',
});

export const removeFromFolderApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/rmhmusic/folders/$id/songs/$songId',
});
