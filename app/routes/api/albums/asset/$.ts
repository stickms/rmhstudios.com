import { createFileRoute } from '@tanstack/react-router';
import { getObject, getObjectSize, getObjectStream, type ByteRange } from '@/lib/storage/s3.server';
import { ALBUM_PREFIX, isSafeAlbumPath, contentTypeForFilename } from '@/lib/storage/keys';
import { parseFormat, negotiateFormat, variantCacheKey } from '@/lib/image-optimize';
import { snapDimension, snapQuality } from '@/lib/images/variant-params';
import { busyResponse, CpuGateFullError, getOrEncodeVariant } from '@/lib/images/variants.server';
import { withRateLimit } from '@/lib/rate-limit';

const IMMUTABLE = 'public, max-age=31536000, immutable';

/** Per-IP budget for on-demand resizes; the encodes themselves also queue behind the shared CPU gate. */
const VARIANT_LIMIT = { prefix: 'album-asset-variant', limit: 60, windowMs: 60_000 } as const;

/** `Range: bytes=a-b | a- | -n` to a {@link ByteRange}, or null for anything else (then ignored, per RFC 9110). */
function parseRange(header: string | null): ByteRange | null {
  const m = header ? /^bytes=(\d*)-(\d*)$/.exec(header.trim()) : null;
  if (!m || (!m[1] && !m[2])) return null;
  if (!m[1]) {
    const suffix = Number.parseInt(m[2]!, 10);
    return Number.isFinite(suffix) && suffix > 0 ? { suffix } : null;
  }
  const start = Number.parseInt(m[1], 10);
  const end = m[2] ? Number.parseInt(m[2], 10) : undefined;
  if (!Number.isFinite(start) || (end !== undefined && (!Number.isFinite(end) || end < start))) return null;
  return end === undefined ? { start } : { start, end };
}

/**
 * GET /api/albums/asset/<albumId>/<file> — stream an album asset from object
 * storage. In production album media is served straight from the CDN; this proxy
 * covers dev / no-CDN (and same-origin fallbacks). Images support on-demand
 * resize/re-encode via ?w/?h/?q/?f (used for blur-up placeholders + nav thumbs).
 *
 * The route is public, so neither path may cost more than a request is worth:
 *  - A resize is snapped to the shared ladder (lib/images/variant-params.ts),
 *    cached, single-flighted and admitted through the CPU gate, like
 *    /api/feed/image, and throttled per IP. Unsnapped, every distinct `?w=` was
 *    a fresh decode + AVIF encode of a 4096px original.
 *  - Everything else streams from the store and honours Range (video seeking),
 *    instead of holding a whole video in memory for each slow reader.
 */
export const Route = createFileRoute('/api/albums/asset/$')({
  server: {
    handlers: {
      GET: async ({ request }) => {
        try {
          const url = new URL(request.url);
          const marker = '/api/albums/asset/';
          const at = url.pathname.indexOf(marker);
          if (at < 0) return new Response('Not Found', { status: 404 });
          const suffix = decodeURIComponent(url.pathname.slice(at + marker.length));
          if (!isSafeAlbumPath(suffix)) return new Response('Not Found', { status: 404 });

          const key = ALBUM_PREFIX + suffix;
          const typeByName = contentTypeForFilename(suffix);

          // On-demand image resize / re-encode (smaller variants, blur-up thumbs).
          const wParam = url.searchParams.get('w');
          const hParam = url.searchParams.get('h');
          const qParam = url.searchParams.get('q');
          const fParam = url.searchParams.get('f');
          if (typeByName.startsWith('image/') && (wParam || hParam || qParam || fParam)) {
            const limited = withRateLimit(request, 'read', VARIANT_LIMIT);
            if (limited) return limited;

            const width = snapDimension(wParam);
            const height = snapDimension(hParam);
            const quality = snapQuality(qParam);
            const format = parseFormat(fParam) ?? negotiateFormat(request.headers.get('accept'));

            let variant;
            try {
              variant = await getOrEncodeVariant({
                cacheKey: variantCacheKey('album', key, { width, height, quality, format }),
                width,
                height,
                quality,
                format,
                // Inside the gate, so the source buffer is only alive while its encode holds a slot.
                load: async () => {
                  const object = await getObject(key);
                  return object ? { bytes: object.body } : null;
                },
              });
            } catch (e) {
              if (e instanceof CpuGateFullError) return busyResponse();
              throw e;
            }
            if (!variant || !variant.ok) return new Response('Not Found', { status: 404 });

            return new Response(variant.image.buffer as unknown as BodyInit, {
              headers: {
                'Content-Type': variant.image.contentType,
                'Cache-Control': IMMUTABLE,
                Vary: 'Accept',
              },
            });
          }

          const range = parseRange(request.headers.get('range'));
          if (range) {
            const part = await getObjectStream(key, range);
            if (part?.range) {
              return new Response(part.body, {
                status: 206,
                headers: {
                  'Content-Type': part.contentType,
                  'Content-Length': String(part.contentLength),
                  'Content-Range': `bytes ${part.range.start}-${part.range.end}/${part.range.total}`,
                  'Accept-Ranges': 'bytes',
                  'Cache-Control': IMMUTABLE,
                },
              });
            }
            // Missing, unsatisfiable, or stored Brotli-encoded (cannot be ranged): a range past the end of an object
            // that exists is a 416; the rest is answered whole below.
            const total = await getObjectSize(key);
            if (total !== null && 'start' in range && range.start >= total) {
              return new Response('Range Not Satisfiable', {
                status: 416,
                headers: { 'Content-Range': `bytes */${total}`, 'Accept-Ranges': 'bytes' },
              });
            }
          }

          const stream = await getObjectStream(key);
          if (stream) {
            return new Response(stream.body, {
              headers: {
                'Content-Type': stream.contentType,
                'Content-Length': String(stream.contentLength),
                'Accept-Ranges': 'bytes',
                'Cache-Control': IMMUTABLE,
              },
            });
          }

          // Not streamable as stored (Brotli-encoded, which only small text-shaped objects are): read it decoded.
          const object = await getObject(key);
          if (!object) return new Response('Not Found', { status: 404 });
          return new Response(object.body as unknown as BodyInit, {
            headers: {
              'Content-Type': object.contentType || typeByName,
              'Cache-Control': IMMUTABLE,
            },
          });
        } catch (error) {
          console.error('Album asset serve error:', error);
          return new Response('Not Found', { status: 404 });
        }
      },
    },
  },
});
