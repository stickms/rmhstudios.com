import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { exportCitations } from '@/lib/rmh-research/cite';
import { libraryExportApi } from '@/lib/rmh-research/library.contract';
import { exportRecords, LIBRARY_NO_STORE } from '@/lib/rmh-research/library/library.server';
import { parseIdList } from '@/lib/rmh-research/library/model';
import { libraryExportQuery } from '@/lib/rmh-research/library/schemas';

/**
 * Up to twenty files per member per ten minutes. An export reads only the member's own rows (the citations are the
 * snapshots taken at save time, so the sources are never asked), but a 5000-paper file is still a large read.
 */
const EXPORT_LIMIT = {
  policy: 'read',
  scope: 'user',
  limit: 20,
  windowMs: 10 * 60_000,
  prefix: 'research-library-export',
} as const;

/**
 * GET /api/research/library/export: the signed-in member's library as a BibTeX, RIS or CSL-JSON download, filtered by
 * tag, status or a list of ids, oldest saved first. Answers with the file itself, as an attachment.
 */
export const route = apiRoute('/api/research/library/export', {
  GET: implement(libraryExportApi, { rateLimit: EXPORT_LIMIT, query: libraryExportQuery }, async ({ userId, query }) => {
    const records = await exportRecords(userId, {
      tag: query.tag,
      status: query.status,
      // The schema has already refused a malformed list, so this is never null here.
      ids: query.ids ? (parseIdList(query.ids) ?? []) : undefined,
    });
    const file = exportCitations(records, query.format);
    return new Response(file.text, {
      headers: {
        ...LIBRARY_NO_STORE,
        'Content-Type': `${file.mime}; charset=utf-8`,
        'Content-Disposition': `attachment; filename="rmh-research-library.${file.ext}"`,
        'X-Content-Type-Options': 'nosniff',
      },
    });
  }),
});
