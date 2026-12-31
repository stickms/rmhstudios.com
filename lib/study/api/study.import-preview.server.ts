import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { previewImportApi } from '@/lib/study/decks.contract';
import { importPreviewBody } from '@/lib/study/decks-schema';
import { parseCards } from '@/lib/study/import';

/** POST /api/study/import-preview — pasted flashcards as cards and rejected lines. Nothing is stored. */
export const route = apiRoute('/api/study/import-preview', {
  POST: implement(previewImportApi, { rateLimit: 'read', body: importPreviewBody }, async ({ body }) =>
    parseCards(body.text, { separator: body.separator, hasHeader: body.hasHeader, swap: body.swap }),
  ),
});
