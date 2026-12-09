import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { readBytesCapped, safeFetch, SsrfError } from '@/lib/ssrf-guard.server';
/**
 * Proxies an external image URL so the client can load it as a blob
 * for re-cropping without CORS issues.
 */

/** Largest source accepted for re-cropping; the body is streamed and refused past this. */
const MAX_IMAGE_BYTES = 20 * 1024 * 1024;

export const route = apiRoute('/api/admin/curated-builds/image/proxy', {
  GET: defineHandler({ auth: 'admin' }, async ({ request }) => {
    const url = new URL(request.url).searchParams.get('url');
    if (!url) {
      return Response.json({ error: 'Missing url parameter' }, { status: 400 });
    }

    let res: Response;
    try {
      res = await safeFetch(url, { timeoutMs: 10_000 });
    } catch (e) {
      if (e instanceof SsrfError) {
        return Response.json({ error: 'Disallowed image URL' }, { status: 400 });
      }
      throw e;
    }
    if (!res.ok) {
      await res.body?.cancel().catch(() => {});
      return Response.json({ error: 'Failed to fetch image' }, { status: 502 });
    }

    const contentType = res.headers.get('content-type') || 'application/octet-stream';
    if (!contentType.startsWith('image/')) {
      await res.body?.cancel().catch(() => {});
      return Response.json({ error: 'Not an image' }, { status: 400 });
    }

    // Streamed with a byte cap (safeFetch's timeout covers the body too), not
    // buffered whole by `arrayBuffer()` before anything could check its size.
    let buffer: Buffer | null;
    try {
      buffer = await readBytesCapped(res, MAX_IMAGE_BYTES);
    } catch {
      return Response.json({ error: 'Failed to fetch image' }, { status: 502 });
    }
    if (!buffer) {
      return Response.json({ error: 'Image too large' }, { status: 413 });
    }

    return new Response(new Uint8Array(buffer), {
      status: 200,
      headers: {
        'Content-Type': contentType,
        'Cache-Control': 'no-store',
      },
    });
  }),
});
