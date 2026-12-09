import { createFileRoute } from '@tanstack/react-router';
import { prisma } from '@/lib/prisma.server';
import { lruL1 } from '@/lib/cached.server';
import { getObject, getObjectRange, getObjectStream } from '@/lib/storage/s3.server';
import { withRateLimit } from '@/lib/rate-limit';
import {
  libraryFileKey,
  libraryPdfKey,
  libraryContentType,
  isSafeLibraryId,
  type LibraryFormat,
} from '@/lib/library/keys';
import { decompressStored, InflateLimitError, isGzipped } from '@/lib/library/compress.server';
import { LIBRARY_PDF_MAX_BYTES_ADMIN } from '@/lib/library/upload-validation';

/**
 * Where a book's bytes live, learned once per document and remembered.
 *
 * pdf.js reads a book as a few hundred 256KB ranges. Answering each by fetching the whole object from R2 and
 * inflating it (the old path) made every range cost the full file in egress, memory and CPU, so a 60MB book took
 * minutes to open. A book stored as plain bytes is served by asking R2 for just the range. A book stored gzipped
 * cannot be ranged at rest, so it is inflated once and the plain bytes are kept in a small, byte-bounded cache that
 * the following ranges slice from. A book's bytes never change under its id, so the layout is safe to keep; whether
 * the book may be served at all is read from its row on every request.
 */
type Layout = { key: string; gzipped: boolean; total: number };
const LAYOUT_TTL_MS = 60 * 60 * 1000;
const INFLATED_TTL_MS = 60 * 60 * 1000;
// Per-process on purpose: the plain bytes of one book are tens of MB, not something to push through Redis, and a miss
// just reads the object again. Both are bounded (entries and bytes) and expire.
const layouts = lruL1('library-file-layout', { maxEntries: 2000 });
const inflated = lruL1('library-file-inflated', { maxEntries: 8, maxBytes: 256 * 1024 * 1024 });

/**
 * Reads of a whole book (a plain GET, or a gzipped book that is not in the inflated cache) are throttled per IP.
 * Ranged reads of a plain book stay unthrottled: pdf.js sends hundreds of them per book, each one cheap.
 */
const FULL_READ_LIMIT = { prefix: 'library-file-full', limit: 30, windowMs: 60_000 } as const;

/** Find the object and whether it is gzipped, without transferring it: a two-byte ranged read. */
async function probeLayout(id: string, candidates: string[]): Promise<Layout | null> {
  const hit = layouts.get<Layout>(id);
  if (hit) return hit;
  for (const key of candidates) {
    const head = await getObjectRange(key, 0, 1);
    if (!head) continue;
    const layout = { key, gzipped: isGzipped(head.body), total: head.total };
    layouts.set(id, layout, LAYOUT_TTL_MS);
    return layout;
  }
  return null;
}

/**
 * GET /api/library/file/$id — stream an uploaded book (PDF or EPUB) from R2.
 *
 * Same-origin so it resolves in every environment (a bare /library/<id>.pdf only
 * works where a CDN fronts R2). The row's `format` decides the content type.
 *
 * Robustness, because uploads were 404-ing in the wild:
 *  - We probe the recorded `pdfKey` first, then the conventional keys, so a row
 *    whose stored key drifted (legacy/null pdfKey, or a format mismatch) still
 *    resolves instead of 404-ing.
 *  - Files are stored gzip-compressed when that saves space, but we INFLATE them
 *    here and serve identity bytes rather than passing `Content-Encoding: gzip`
 *    through — a CDN/proxy that strips or double-applies the encoding was leaving
 *    the browser with compressed bytes pdf.js couldn't parse.
 *  - HTTP Range is honoured so pdf.js can stream/seek large files.
 *  - A genuine miss, a deleted book and a hidden book are a 404; an unexpected
 *    error is a 500 (and is never cached), so a transient storage hiccup can be
 *    retried, not pinned.
 */
export const Route = createFileRoute('/api/library/file/$id')({
  server: {
    handlers: {
      GET: async ({ params, request }) => {
        const { id } = params;
        if (!isSafeLibraryId(id)) return new Response('Not Found', { status: 404 });

        let doc: {
          format: string | null;
          pdfKey: string | null;
          sizeBytes?: number | null;
          hidden: boolean;
        } | null;
        try {
          doc = await prisma.libraryDocument.findUnique({
            where: { id },
            select: { format: true, pdfKey: true, sizeBytes: true, hidden: true },
          });
        } catch (error) {
          console.error('Library file lookup error:', error);
          return new Response('Server Error', { status: 500 });
        }
        // A book is served only while its row exists and is not hidden. A hidden
        // row is how an admin takes a book down after a report, and every other
        // read (getBook, listAllBooks) already treats it as gone; serving the
        // bytes by id here made the takedown a no-op. A missing row is a deleted
        // book (the static catalog that once had files without rows is gone).
        // Checked before the per-process caches below, so a deleted or hidden
        // book is never answered from memory either.
        if (!doc || doc.hidden) return new Response('Not Found', { status: 404 });

        const format: LibraryFormat = doc.format === 'epub' ? 'epub' : 'pdf';
        const other: LibraryFormat = format === 'pdf' ? 'epub' : 'pdf';
        // Recorded key first, then conventional keys for both formats.
        const candidates = Array.from(
          new Set(
            [doc.pdfKey ?? undefined, libraryFileKey(id, format), libraryFileKey(id, other), libraryPdfKey(id)].filter(
              (k): k is string => Boolean(k),
            ),
          ),
        );

        const range = request.headers.get('range');
        const m = range ? /^bytes=(\d*)-(\d*)$/.exec(range.trim()) : null;
        const wantsRange = Boolean(m && (m[1] || m[2]));

        const baseHeaders = {
          'Content-Type': libraryContentType(format),
          'Content-Disposition': 'inline',
          // Revocable, not `immutable` for a year: the bytes never change under an
          // id, but a book can be hidden or deleted, and a year-long shared copy
          // would outlive the takedown. An hour keeps re-opens and pdf.js's range
          // reads cheap.
          'Cache-Control': 'public, max-age=3600',
          'Accept-Ranges': 'bytes',
        };

        // A ranged read of a plain-bytes book asks R2 for just that range.
        if (wantsRange) {
          try {
            const layout = await probeLayout(id, candidates);
            // No layout (missing, or stored in a way that cannot be ranged): the whole-file path below answers.
            if (layout && !layout.gzipped) {
              const total = layout.total;
              // `bytes=-N` is the last N bytes.
              const start = m![1] ? parseInt(m![1], 10) : Math.max(0, total - parseInt(m![2]!, 10));
              const end = m![1] && m![2] ? Math.min(parseInt(m![2], 10), total - 1) : total - 1;
              if (!Number.isFinite(start) || start > end || start >= total) {
                return new Response('Range Not Satisfiable', {
                  status: 416,
                  headers: { 'Content-Range': `bytes */${total}`, 'Accept-Ranges': 'bytes' },
                });
              }
              const part = await getObjectRange(layout.key, start, end);
              if (part) {
                return new Response(part.body as unknown as BodyInit, {
                  status: 206,
                  headers: {
                    ...baseHeaders,
                    'Content-Range': `bytes ${part.start}-${part.end}/${part.total}`,
                    'Content-Length': String(part.body.length),
                  },
                });
              }
            }
          } catch (error) {
            console.error('Library range fetch error:', error);
            return new Response('Server Error', { status: 500 });
          }
        }

        // One charge per request, however many whole-object paths it tries.
        let charged = false;
        const chargeFullRead = (): Response | null => {
          if (charged) return null;
          charged = true;
          return withRateLimit(request, 'read', FULL_READ_LIMIT);
        };

        // A plain GET of a plain-bytes book streams from the store instead of holding the whole book in memory
        // until a (possibly slow) client has read it. pdf.js opens a book with one such GET and cancels it once it
        // has the headers, which now also stops the read from R2.
        if (!wantsRange) {
          const limited = chargeFullRead();
          if (limited) return limited;
          try {
            const layout = await probeLayout(id, candidates);
            if (layout && !layout.gzipped) {
              const stream = await getObjectStream(layout.key);
              if (stream) {
                return new Response(stream.body, {
                  headers: { ...baseHeaders, 'Content-Length': String(stream.contentLength) },
                });
              }
            }
          } catch (error) {
            console.error('Library file stream error:', error);
            return new Response('Server Error', { status: 500 });
          }
        }

        // Gzipped books and anything the paths above could not answer: read it, inflate it once, and keep the plain
        // bytes for the ranges that follow.
        let body: Buffer | null = inflated.get<Buffer>(id) ?? null;
        if (!body) {
          const limited = chargeFullRead();
          if (limited) return limited;
          let stored: Buffer | null = null;
          try {
            for (const key of candidates) {
              const object = await getObject(key);
              if (object) {
                stored = object.body;
                break;
              }
            }
          } catch (error) {
            console.error('Library file fetch error:', error);
            return new Response('Server Error', { status: 500 });
          }
          if (!stored) return new Response('Not Found', { status: 404 });
          // A book the server gzipped inflates to exactly the size it was uploaded at (`sizeBytes`), and no book is
          // larger than the admin ceiling. Anything that inflates past both is not one of ours: refuse it rather
          // than inflate an unbounded stream on the event loop.
          const maxOutputLength = Math.max(doc?.sizeBytes ?? 0, LIBRARY_PDF_MAX_BYTES_ADMIN);
          try {
            body = decompressStored(stored, maxOutputLength);
          } catch (error) {
            if (error instanceof InflateLimitError) {
              console.error(`Library file ${id}: stored object inflates past ${maxOutputLength} bytes; refusing it.`);
              return new Response('Server Error', { status: 500 });
            }
            throw error;
          }
          if (isGzipped(stored)) inflated.set(id, body, INFLATED_TTL_MS, body.length);
        }
        const total = body.length;
        const headers: Record<string, string> = baseHeaders;

        // Single-range support so pdf.js can stream and seek large books.
        if (m && (m[1] || m[2])) {
          // `bytes=-N` is the last N bytes.
          let start = m[1] ? parseInt(m[1], 10) : Math.max(0, total - parseInt(m[2]!, 10));
          let end = m[1] && m[2] ? parseInt(m[2], 10) : total - 1;
          if (Number.isNaN(start)) start = 0;
          if (Number.isNaN(end) || end >= total) end = total - 1;
          if (start > end || start >= total) {
            return new Response('Range Not Satisfiable', {
              status: 416,
              headers: { 'Content-Range': `bytes */${total}`, 'Accept-Ranges': 'bytes' },
            });
          }
          const chunk = body.subarray(start, end + 1);
          return new Response(chunk as unknown as BodyInit, {
            status: 206,
            headers: { ...headers, 'Content-Range': `bytes ${start}-${end}/${total}`, 'Content-Length': String(chunk.length) },
          });
        }

        return new Response(body as unknown as BodyInit, {
          headers: { ...headers, 'Content-Length': String(total) },
        });
      },
    },
  },
});
