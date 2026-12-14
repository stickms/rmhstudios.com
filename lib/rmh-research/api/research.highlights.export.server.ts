import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { highlightExportApi } from '@/lib/rmh-research/highlights.contract';
import { exportQuoteBank } from '@/lib/rmh-research/highlights/highlights.server';
import { highlightExportQuery } from '@/lib/rmh-research/highlights/schemas';
import { LIBRARY_NO_STORE } from '@/lib/rmh-research/library/library.server';

/**
 * Up to twenty files per member per ten minutes, as the library's own export. The bank reads only the member's own
 * rows and the citation snapshots taken at save time, so the sources are never asked.
 */
const EXPORT_LIMIT = {
  policy: 'read',
  scope: 'user',
  limit: 20,
  windowMs: 10 * 60_000,
  prefix: 'research-highlights-export',
} as const;

/**
 * GET /api/research/highlights/export: every passage the signed-in member kept, with its paper's citation, page and
 * section, as a Markdown or CSV download. Answers with the file itself, as an attachment.
 */
export const route = apiRoute('/api/research/highlights/export', {
  GET: implement(highlightExportApi, { rateLimit: EXPORT_LIMIT, query: highlightExportQuery }, async ({ userId, query }) => {
    const file = await exportQuoteBank(userId, { format: query.format, style: query.style ?? 'apa', tag: query.tag });
    return new Response(file.text, {
      headers: {
        ...LIBRARY_NO_STORE,
        'Content-Type': `${file.mime}; charset=utf-8`,
        'Content-Disposition': `attachment; filename="rmh-research-quotes.${file.ext}"`,
        'X-Content-Type-Options': 'nosniff',
      },
    });
  }),
});
