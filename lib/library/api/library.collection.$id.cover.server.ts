import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/library/collections.contract';
import { checkRateLimit } from '@/lib/rate-limit.server';
import { generateCollectionCover } from '@/lib/library/collections.server';
import { isSafeLibraryId } from '@/lib/library/keys';

/**
 * POST /api/library/collection/$id/cover — generate an AI cover image for a
 * collection (xAI / Grok) and store it. Owner-or-admin only. Each call is a paid
 * image generation, so it is held three ways: per IP (the wrapper, shared across
 * processes), per account whatever the number of IPs it uses, and by the
 * site-wide daily image budget `generateCollectionCover` reserves from.
 */
const COVERS_PER_HOUR = 10;
const HOUR_MS = 60 * 60_000;
const TOO_MANY = 'Too many cover generations. Try again later.';

export const route = apiRoute('/api/library/collection/$id/cover', {
  POST: implement(
    C.generateLibraryCollectionCoverApi,
    {
      rateLimit: {
        limit: COVERS_PER_HOUR,
        windowMs: HOUR_MS,
        prefix: 'library-collection-cover',
        scope: 'user',
        message: TOO_MANY,
      },
    },
    async ({ params, userId, isAdmin }) => {
      if (!isSafeLibraryId(params.id))
        return Response.json({ error: 'Not found.' }, { status: 404 });

      // Keyed by the account alone and at the raw number (a cost limit, not a courtesy one).
      const perAccount = await checkRateLimit(userId, {
        limit: COVERS_PER_HOUR,
        windowMs: HOUR_MS,
        prefix: 'library-collection-cover:user',
        applyMultiplier: false,
      });
      if (!perAccount.allowed) {
        return Response.json(
          { error: TOO_MANY },
          { status: 429, headers: { 'Retry-After': String(perAccount.retryAfter) } },
        );
      }

      const result = await generateCollectionCover({ id: userId, isAdmin }, params.id);
      if (!result.ok) return Response.json({ error: result.error }, { status: result.status });
      return Response.json({ ok: true, ...result.value });
    },
  ),
});
