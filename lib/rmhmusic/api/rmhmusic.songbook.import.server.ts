import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { importPageBody, MAX_STRIP_CHARS, MAX_STRIPS } from '@/lib/rmhmusic/import/import-schema';
import { importPageApi, importQuotaApi } from '@/lib/rmhmusic/import/import.contract';
import { importPage, importQuota } from '@/lib/rmhmusic/import/import.server';

/** `GET`: pages left this month. `POST`: read one page of sheet music into a score preview (nothing is saved). */
export const route = apiRoute('/api/rmhmusic/songbook/import', {
  GET: implement(importQuotaApi, { rateLimit: 'read' }, async ({ userId }) => importQuota(userId)),
  POST: implement(
    importPageApi,
    { rateLimit: 'ai', body: importPageBody, maxBodyBytes: MAX_STRIPS * MAX_STRIP_CHARS + 20_000 },
    async ({ userId, body }) => importPage(userId, body),
  ),
});
