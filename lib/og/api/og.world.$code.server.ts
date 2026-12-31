import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { renderPageCard } from '@/lib/og/page-card.server';
import { WorldRefusal } from '@/lib/worlds/auth.server';
import { WORLD_GAMES } from '@/lib/worlds/games';
import { CODE_LOOKUPS } from '@/lib/worlds/preview.server';
import { readJoinCode, showJoinCode } from '@/lib/worlds/rules';
import { worldByCode } from '@/lib/worlds/worlds.server';

/**
 * GET /api/og/world/$code: the picture of an invite to a hosted world (docs/hosted-worlds.md), with the art of its game.
 *
 * It answers whether a code is right, so it counts as a lookup of one. Not who plays now: the picture outlives that. Ten
 * minutes, so that a new code or a deleted world takes it down.
 */
export const route = apiRoute('/api/og/world/$code', {
  GET: defineHandler({ auth: 'none', rateLimit: CODE_LOOKUPS }, async ({ params }) => {
    const code = readJoinCode(params.code ?? '');
    const world =
      code &&
      (await worldByCode(null, code).catch((error: unknown) => {
        if (error instanceof WorldRefusal) return null;
        throw error;
      }));
    if (!world) return new Response('Not found', { status: 404 });

    const game = WORLD_GAMES[world.game];
    const png = await renderPageCard({
      cacheKey: `world:${code}:${JSON.stringify([world.name, world.owner.name, world.maxPlayers, world.locked])}`,
      eyebrow: 'Invite',
      lead: game.name,
      title: world.name,
      subtitle: `${world.owner.name} invites you to play.`,
      art: game.art,
      path: `/join/${showJoinCode(code)}`,
      stats: [
        {
          value: String(world.maxPlayers),
          label: world.maxPlayers === 1 ? 'place' : 'places',
          lead: true,
        },
        ...(world.locked ? [{ value: 'Password', label: 'needed' }] : []),
      ],
    });
    return new Response(new Uint8Array(png), {
      headers: {
        'Content-Type': 'image/png',
        'Cache-Control': 'public, max-age=600, s-maxage=600',
        'X-Robots-Tag': 'noindex',
      },
    });
  }),
});
