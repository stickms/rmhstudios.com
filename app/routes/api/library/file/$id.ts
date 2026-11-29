import { createFileRoute } from '@tanstack/react-router';
import { prisma } from '@/lib/prisma.server';
import { getObject, getObjectRange } from '@/lib/storage/s3.server';
import {
  libraryFileKey,
  libraryPdfKey,
  libraryContentType,
  isSafeLibraryId,
  type LibraryFormat,
} from '@/lib/library/keys';
import { decompressStored, isGzipped } from '@/lib/library/compress.server';

/**
 * Where a book's bytes live, learned once per document and remembered.
 *
 * pdf.js reads a book as a few hundred 256KB ranges. Answering each by fetching the whole object from R2 and
 * inflating it (the old path) made every range cost the full file in egress, memory and CPU, so a 60MB book took
 * minutes to open. A book stored as plain bytes is served by asking R2 for just the range. A book stored gzipped
 * cannot be ranged at rest, so it is inflated once and the plain bytes are kept in a small, byte-bounded cache that
 * the following ranges slice from. A book's bytes never change under its id (the response is `immutable`), so the
 * layout is safe to keep.
 */
type Layout = { key: string; gzipped: boolean; total: number };
const LAYOUT_TTL_MS = 60 * 60 * 1000;
const layouts = new Map<string, Layout & { at: number }>();
const INFLATED_BUDGET = 256 * 1024 * 1024;
const inflated = new Map<string, Buffer>();
let inflatedBytes = 0;

function rememberInflated(id: string, body: Buffer) {
  if (body.length > INFLATED_BUDGET) return;
  inflated.set(id, body);
  inflatedBytes += body.length;
  for (const [oldId, old] of inflated) {
    if (inflatedBytes <= INFLATED_BUDGET || oldId === id) break;
    inflated.delete(oldId);
    inflatedBytes -= old.length;
  }
}

/** Find the object and whether it is gzipped, without transferring it: a two-byte ranged read. */
async function probeLayout(id: string, candidates: string[]): Promise<Layout | null> {
  const hit = layouts.get(id);
  if (hit && Date.now() - hit.at < LAYOUT_TTL_MS) return hit;
  for (const key of candidates) {
    const head = await getObjectRange(key, 0, 1);
    if (!head) continue;
    const layout = { key, gzipped: isGzipped(head.body), total: head.total };
    layouts.set(id, { ...layout, at: Date.now() });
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
 *  - A genuine miss is a 404; an unexpected error is a 500 (and is never cached
 *    as immutable), so a transient storage hiccup can be retried, not pinned.
 */
export const Route = createFileRoute('/api/library/file/$id')({
  server: {
    handlers: {
      GET: async ({ params, request }) => {
        const { id } = params;
        if (!isSafeLibraryId(id)) return new Response('Not Found', { status: 404 });

        let doc: { format: string | null; pdfKey: string | null } | null;
        try {
          doc = await prisma.libraryDocument.findUnique({
            where: { id },
            select: { format: true, pdfKey: true },
          });
        } catch (error) {
          console.error('Library file lookup error:', error);
          return new Response('Server Error', { status: 500 });
        }

        const format: LibraryFormat = doc?.format === 'epub' ? 'epub' : 'pdf';
        const other: LibraryFormat = format === 'pdf' ? 'epub' : 'pdf';
        // Recorded key first, then conventional keys for both formats.
        const candidates = Array.from(
          new Set(
            [doc?.pdfKey ?? undefined, libraryFileKey(id, format), libraryFileKey(id, other), libraryPdfKey(id)].filter(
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
          'Cache-Control': 'public, max-age=31536000, immutable',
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
                return new Response(new Uint8Array(part.body), {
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

        // Whole-file reads, gzipped books and anything the ranged path could not answer: read it, inflate it once,
        // and keep the plain bytes for the ranges that follow.
        let body: Buffer | null = inflated.get(id) ?? null;
        if (!body) {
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
          body = decompressStored(stored);
          if (isGzipped(stored)) rememberInflated(id, body);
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
          return new Response(new Uint8Array(chunk), {
            status: 206,
            headers: { ...headers, 'Content-Range': `bytes ${start}-${end}/${total}`, 'Content-Length': String(chunk.length) },
          });
        }

        return new Response(new Uint8Array(body), {
          headers: { ...headers, 'Content-Length': String(total) },
        });
      },
    },
  },
});
