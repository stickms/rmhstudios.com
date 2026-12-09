import { apiRoute } from '@/lib/api/route.server';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { defineHandler } from '@/lib/api/handler.server';
import { resolvePathUnder } from '@features/slice-it/engine/upload-validation';
import { parseFormat, negotiateFormat, variantCacheKey } from '@/lib/image-optimize';
import { snapDimension, snapQuality } from '@/lib/images/variant-params';
import { busyResponse, CpuGateFullError, getOrEncodeVariant } from '@/lib/images/variants.server';
import { getObject } from '@/lib/storage/s3.server';
import { curatedBuildImageKey, contentTypeForFilename, isSafeFilename } from '@/lib/storage/keys';

/**
 * Stored thumbnails are at most this wide/tall (`BUILD_THUMB_MAX_DIM` in
 * admin.curated-builds.image.server.ts) and the encoder never enlarges, so a
 * larger request cannot produce different bytes: clamping it here keeps it from
 * minting a separate variant key (and a separate encode).
 */
const STORED_MAX_DIM = 1280;

function snapToStored(raw: string | null): number | undefined {
  const n = snapDimension(raw);
  return n === undefined ? undefined : Math.min(n, STORED_MAX_DIM);
}

/**
 * Serve a curated build thumbnail.
 *
 * Reads object storage first and falls back to the old `db/builds` local-disk
 * path, because thumbnails uploaded before the move are still only on whichever
 * web container happened to receive them.
 *
 * On-demand resizes are snapped to the shared variant ladder and go through
 * `getOrEncodeVariant` (variant LRU, single-flight, CPU gate), as
 * `/api/feed/image/$filename` does: the route is public, and every distinct
 * `w`/`h`/`q`/`f` used to be its own uncached sharp encode on the web tier.
 */
export const route = apiRoute('/api/admin/curated-builds/image/$filename', {
  GET: defineHandler(
    {
      auth: 'none',
      // Generous (a catalog page shows many thumbnails, each fetched twice cold)
      // but finite: cache hits are cheap, cold encodes are not.
      rateLimit: { limit: 300, windowMs: 60_000, prefix: 'curated-build-image', message: 'Rate limited' },
    },
    async ({ request, params }) => {
      const { filename } = params;
      if (!isSafeFilename(filename)) {
        return Response.json({ error: 'Invalid filename' }, { status: 400 });
      }

      const url = new URL(request.url);
      const wParam = url.searchParams.get('w');
      const hParam = url.searchParams.get('h');
      const qParam = url.searchParams.get('q');
      const fParam = url.searchParams.get('f');

      if (wParam || hParam || qParam || fParam) {
        // Snapped, not used as sent: see lib/images/variant-params.ts.
        const width = snapToStored(wParam);
        const height = snapToStored(hParam);
        const quality = snapQuality(qParam);
        const format = parseFormat(fParam) ?? negotiateFormat(request.headers.get('accept'));

        // The source read happens inside the gate, with the encode, and is shared
        // by concurrent misses for one key.
        let variant;
        try {
          variant = await getOrEncodeVariant({
            cacheKey: variantCacheKey('curated-build', filename, { width, height, quality, format }),
            width,
            height,
            quality,
            format,
            load: async () => {
              const bytes = await readThumbnail(filename);
              return bytes ? { bytes } : null;
            },
          });
        } catch (e) {
          if (e instanceof CpuGateFullError) return busyResponse();
          throw e;
        }
        if (!variant || !variant.ok) return Response.json({ error: 'File not found' }, { status: 404 });

        return new Response(variant.image.buffer as unknown as BodyInit, {
          headers: {
            'Content-Type': variant.image.contentType,
            'Cache-Control': 'public, max-age=31536000, immutable',
            'Access-Control-Allow-Origin': '*',
            Vary: 'Accept',
          },
        });
      }

      const buffer = await readThumbnail(filename);
      if (!buffer) return Response.json({ error: 'File not found' }, { status: 404 });

      return new Response(new Uint8Array(buffer), {
        headers: {
          'Content-Type': contentTypeForFilename(filename),
          'Cache-Control': 'public, max-age=31536000, immutable',
          'Access-Control-Allow-Origin': '*',
        },
      });
    },
  ),
});

/** Object storage, then the pre-2026-08-06 local-disk location. */
async function readThumbnail(filename: string): Promise<Buffer | null> {
  const stored = await getObject(curatedBuildImageKey(filename));
  if (stored) return stored.body;

  const legacyDir = path.join(process.cwd(), 'db', 'builds');
  const legacyPath = resolvePathUnder(legacyDir, filename);
  if (!legacyPath) return null;
  try {
    return await readFile(legacyPath);
  } catch {
    return null;
  }
}
