/** Contracts for sheet-music import. Client-safe. The rules are `import.server.ts`. */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { ImportQuota, ImportResult, importPageBody } from './import-schema';

export const importQuotaApi = endpoint<{ res: ImportQuota }>()({
  method: 'GET',
  path: '/api/rmhmusic/songbook/import',
});

export const importPageApi = endpoint<{ body: z.infer<typeof importPageBody>; res: ImportResult }>()({
  method: 'POST',
  path: '/api/rmhmusic/songbook/import',
});
