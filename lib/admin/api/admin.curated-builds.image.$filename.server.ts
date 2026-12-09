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
 * Serve a curated build thumbnail.
 *
 * Reads object storage first and falls back to the old `db/builds` local-disk
 * path, because thumbnails uploaded before the move are still only on whichever
 * web container happened to receive them.
 *
 * Public, so a resize is snapped to the shared ladder, cached, single-flighted
 * and admitted through the CPU gate (lib/images/variants.server.ts) like
 * /api/feed/image, and the route is throttled per IP. Unsnapped, every distinct
 * `?w=` was its own decode + encode.
 */
export const route = apiRoute('/api/admin/curated-builds/image/$filename', {
  GET: defineHandler({ auth: 'none', rateLimit: 'read' }, async ({ request, params }) => {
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
      const width = snapDimension(wParam);
      const height = snapDimension(hParam);
      const quality = snapQuality(qParam);
      const format = parseFormat(fParam) ?? negotiateFormat(request.headers.get('accept'));

      // Thumbnail names are random UUIDs and never rewritten, so a cached variant cannot go stale.
      let variant;
      try {
        variant = await getOrEncodeVariant({
          cacheKey: variantCacheKey('curated-build', filename, { width, height, quality, format }),
          width,
          height,
          quality,
          format,
          load: async () => {
            const source = await readThumbnail(filename);
            return source ? { bytes: source } : null;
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

    return new Response(buffer as unknown as BodyInit, {
      headers: {
        'Content-Type': contentTypeForFilename(filename),
        'Cache-Control': 'public, max-age=31536000, immutable',
        'Access-Control-Allow-Origin': '*',
      },
    });
  }),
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
