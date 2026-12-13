import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { pdfFileApi, type PdfUnavailableReason } from '@/lib/rmh-research/pdf.contract';
import {
  chargePdfFetch,
  ensurePdf,
  forgetStoredPdf,
  normalizePdfId,
  pdfFetchNeeded,
  pdfFilename,
  pdfStorageKey,
  storedPdfSize,
} from '@/lib/rmh-research/scholar/pdf.server';
import { contentRange, parseByteRange, unsatisfiedRange } from '@/lib/rmh-research/scholar/range';
import { pdfQuery } from '@/lib/rmh-research/scholar/schemas';
import { getObjectStream } from '@/lib/storage/s3.server';

/**
 * Reads of stored PDFs. pdf.js reads a paper as 256 KB ranges, a few hundred for a long one, each a cheap ranged read
 * from storage, so the limit only stops a runaway client. Fetching a paper not stored yet is charged to the fetch
 * budget (`chargePdfFetch`) as well.
 */
const READ_LIMIT = { policy: 'read', limit: 600, windowMs: 60_000, prefix: 'research-pdf-read' } as const;

const NO_STORE = { 'Cache-Control': 'no-store' };

function noPdf(reason: PdfUnavailableReason, landingUrl: string | null, hostUrl: string | null): Response {
  return Response.json({ ...refusalBody('NOT_FOUND'), reason, landingUrl, hostUrl }, { status: 404, headers: NO_STORE });
}

/**
 * The stored copy's size, fetching the paper first when none is stored. Charged to the fetch budget only when a host
 * may be asked, not for a paper whose answer is `none` or `licence`.
 */
async function sizeOrFetch(request: Request, id: string): Promise<number | Response> {
  const size = await storedPdfSize(id);
  if (size !== null) return size;
  if (await pdfFetchNeeded(id)) {
    const limited = await chargePdfFetch(request);
    if (limited) return limited;
  }
  const made = await ensurePdf(id);
  return made.ok ? made.bytes : noPdf(made.reason, made.landingUrl, made.hostUrl);
}

/**
 * GET /api/research/pdf?id=: a paper's stored open-access PDF for the site's reader, same-origin because the CSP
 * does not let the browser fetch a publisher's host. Answers one HTTP range at a time (206, or 416 past the end) and
 * the whole file otherwise, streamed from storage. A paper that is not stored yet is fetched first, as the prepare
 * route would. Cached for a day anywhere: the bytes under an id do not change while the copy is kept, and are the
 * same for every reader.
 */
export const route = apiRoute('/api/research/pdf', {
  GET: implement(pdfFileApi, { auth: 'none', rateLimit: READ_LIMIT, query: pdfQuery }, async ({ request, query }) => {
    const id = normalizePdfId(query.id);
    if (!id) return noPdf('none', null, null);

    const headers = {
      'Content-Type': 'application/pdf',
      'Content-Disposition': `inline; filename="${pdfFilename(id)}"`,
      'X-Content-Type-Options': 'nosniff',
      'Cache-Control': 'public, max-age=86400',
      'Accept-Ranges': 'bytes',
    };
    // Two passes at most. This process may remember the size of a copy the daily prune has since deleted: the read
    // then finds nothing, the size is forgotten, and the second pass fetches the paper again.
    for (let pass = 0; pass < 2; pass++) {
      const size = await sizeOrFetch(request, id);
      if (size instanceof Response) return size;
      const range = parseByteRange(request.headers.get('range'), size);
      if (range.kind === 'unsatisfiable') {
        return new Response(null, {
          status: 416,
          headers: { ...NO_STORE, 'Content-Range': unsatisfiedRange(size), 'Accept-Ranges': 'bytes' },
        });
      }

      const stream = await getObjectStream(
        pdfStorageKey(id),
        range.kind === 'range' ? { start: range.start, end: range.end } : undefined,
      );
      if (!stream) {
        forgetStoredPdf(id);
        continue;
      }
      if (range.kind === 'range') {
        const got = stream.range ?? { start: range.start, end: range.end, total: size };
        return new Response(stream.body, {
          status: 206,
          headers: {
            ...headers,
            'Content-Range': contentRange(got.start, got.end, got.total),
            'Content-Length': String(stream.contentLength),
          },
        });
      }
      return new Response(stream.body, { headers: { ...headers, 'Content-Length': String(stream.contentLength) } });
    }
    // Stored, then gone again before it could be read: the next request looks afresh.
    return noPdf('none', null, null);
  }),
});
