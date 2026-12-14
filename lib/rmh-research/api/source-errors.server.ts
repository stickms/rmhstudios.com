/**
 * The answer when an index the request depended on did not answer: 503 with the index's name and, when known, the
 * time it is worth asking again, never cached. The page says which index failed, not that the paper does not exist.
 */
import type { SourceError } from '@/lib/rmh-research/scholar/net/http.server';

export function sourceUnavailable(err: SourceError): Response {
  const retry = err.until ? Math.max(5, Math.ceil((err.until - Date.now()) / 1000)) : 60;
  return Response.json(
    { error: 'source', source: err.source, until: err.until ? new Date(err.until).toISOString() : null },
    { status: 503, headers: { 'Retry-After': String(retry), 'Cache-Control': 'no-store' } },
  );
}
