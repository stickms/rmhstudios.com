import { createFileRoute } from '@tanstack/react-router';
import { apiError, defineHandler } from '@/lib/api/handler.server';
import { GAME_ASSET_RATE_LIMIT, gameAssetHeaders, readGameAsset } from '@/lib/tf2-game/assets/store.server';

// Harmonic's CC0 photographic materials (harmonic-game/ in storage: tex/<sha1>.webp and
// photo/index.json, built by scripts/harmonic/build-assets.ts), served exactly like the HL2
// demo's (app/routes/api/hl2-game/assets/$.ts). Absent until the channel is published; the
// client then keeps its procedural materials.
export const Route = createFileRoute('/api/harmonic-game/assets/$')({
  server: {
    handlers: {
      GET: defineHandler(
        {
          auth: 'none',
          // Same bucket as the other game channels: a level's textures are immutable, cached for
          // a year, and fetched once each.
          rateLimit: GAME_ASSET_RATE_LIMIT,
          etag: false,
        },
        async ({ params, request }) => {
          const path = (params as Record<string, string>)._splat ?? '';
          const file = await readGameAsset(
            path,
            request.headers.get('accept-encoding') ?? '',
            'harmonic',
          );
          if (!file) return apiError('Not found', 404);
          return new Response(new Uint8Array(file.body), {
            headers: gameAssetHeaders(path, file),
          });
        },
      ),
    },
  },
});
